"""Sets up and runs the round-2 comparison with a free model through the OpenCode CLI.

Two working directories, one per condition, each with its own `opencode.json`:

  C/  the PDFs only. Tools: read, grep, glob, list; shell commands limited to pdftotext,
      pdfinfo, grep, head, tail, sed, wc. No edits, no web, nothing outside the folder.
  S/  the same, plus pdfsift (a wrapper in bin/) and an AGENTS.md with the snippet of
      integrations/, which OpenCode loads as project instructions, as it would in a real
      project.

Python is not allowed in either: a model that may run any Python may run anything
(the experiment's rule: model-driven tools get a fixed program, never a free shell).

  python -I evals/agents/opencode_sandbox.py setup --out DIR --pdfsift EXE --pdfium DLL
  python -I evals/agents/opencode_sandbox.py run --out DIR --model openrouter/... TASK...

`run` appends one line per task and condition to DIR/results.jsonl with the answer and
the token counts OpenCode reports (its JSON events), in the format round2.py scores.
The OpenRouter key is read by OpenCode from OPENROUTER_API_KEY; it is never printed.
"""
import argparse, json, os, re, shutil, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
from round2 import PROMPT, snippet  # noqa: E402

SHELL_OK = ["pdftotext *", "pdfinfo *", "grep *", "head *", "tail *", "sed -n *", "wc *"]



def load_tasks():
    """tasks.json plus the later task lists (tasks-round4.json, ...): ids are unique."""
    out = []
    for f in sorted(HERE.glob("tasks*.json")):
        out += json.loads(f.read_text("utf8"))
    return out

def config(extra_ok, model):
    bash = {"*": "deny"}
    for p in SHELL_OK + extra_ok:
        bash[p] = "allow"
    return {
        "$schema": "https://opencode.ai/config.json",
        # The session title is written by a "small model", by default a paid one: keep
        # every call on the free model under test.
        "model": model,
        "small_model": model,
        "permission": {
            "edit": "deny",
            "webfetch": "deny",
            "websearch": "deny",
            "external_directory": "deny",
            "task": "deny",
            # Skills installed on the machine (e.g. a "pdf" skill teaching pypdf) would
            # steer both conditions; the experiment controls the instructions itself.
            "skill": "deny",
            "read": "allow",
            "grep": "allow",
            "glob": "allow",
            "list": "allow",
            "bash": bash,
        },
    }


def setup(a):
    out = Path(a.out)
    tasks = load_tasks()
    for cond in ("C", "S"):
        d = out / cond
        (d / "pdfs").mkdir(parents=True, exist_ok=True)
        for t in tasks:
            src = ROOT / t["pdf"]
            if not (d / "pdfs" / src.name).exists():
                shutil.copyfile(src, d / "pdfs" / src.name)
        extra = []
        if cond == "S":
            wrapper = d / "bin" / "pdfsift"
            wrapper.parent.mkdir(exist_ok=True)
            wrapper.write_text(
                f'#!/bin/sh\nPDFSIFT_PDFIUM="{Path(a.pdfium).as_posix()}" '
                f'exec "{Path(a.pdfsift).as_posix()}" "$@"\n',
                "utf8",
            )
            extra = ["bin/pdfsift *", "./bin/pdfsift *"]
            (d / "AGENTS.md").write_text(
                snippet() + "\n\npdfsift is installed here: run it as `bin/pdfsift` "
                "(for example `bin/pdfsift info pdfs/file.pdf`).\n",
                "utf8",
            )
        (d / "opencode.json").write_text(json.dumps(config(extra, a.model), indent=2), "utf8")
    print(f"sandboxes ready in {out}")


def tokens_of(events):
    """Sum of the token counts of every step, as OpenCode reports them."""
    total = {"input": 0, "output": 0, "reasoning": 0, "cache_read": 0}
    tools = []
    for e in events:
        part = e.get("part") or {}
        if e.get("type") == "step_finish" or part.get("type") == "step-finish":
            t = part.get("tokens") or {}
            total["input"] += t.get("input", 0)
            total["output"] += t.get("output", 0)
            total["reasoning"] += t.get("reasoning", 0)
            total["cache_read"] += (t.get("cache") or {}).get("read", 0)
        if part.get("type") == "tool":
            inp = (part.get("state") or {}).get("input") or {}
            tools.append(inp.get("command") or part.get("tool", "?"))
    return total, tools


def denials(events):
    """Tool calls OpenCode refused because they pointed outside the sandbox (a model that
    passes an invented `workdir` such as /workspace): (count, how many were pdfsift)."""
    n = pdfsift = 0
    for e in events:
        part = e.get("part") or {}
        st = part.get("state") or {}
        if part.get("type") == "tool" and st.get("status") == "error"                 and "external_directory" in str(st.get("error") or ""):
            n += 1
            pdfsift += "pdfsift" in str((st.get("input") or {}).get("command") or "")
    return n, pdfsift


# Same sentence in both conditions; off by default so a round started without it is not
# mixed (round 6 ran without it).
CWD_HINT = ("The working directory already is the folder that contains pdfs/: run commands "
            "from it with relative paths, without a workdir argument or absolute paths. ")


def text_of(events):
    # Text parts are separate events; "ANSWER:" may start a part with no newline before.
    return "\n".join(
        (e.get("part") or {}).get("text", "")
        for e in events
        if (e.get("part") or {}).get("type") == "text"
    )


QUOTA = re.compile(r"Free usage limit reached|Rate limit exceeded: free-models-per-day")
LOG = Path.home() / ".local" / "share" / "opencode" / "log" / "opencode.log"


def log_size():
    return LOG.stat().st_size if LOG.exists() else 0


def log_since(pos, model):
    """Log lines written since `pos` about `model` (runs of other models share the log)."""
    if not LOG.exists():
        return ""
    with open(LOG, "rb") as f:
        f.seek(pos)
        text = f.read().decode("utf8", "replace")
    lines = [l for l in text.splitlines() if f"modelID={model} " in l]
    return " ".join(lines)


KEEP = {"pdfs", "bin", "opencode.json", "AGENTS.md"}


def clean(d):
    for p in d.iterdir():
        if p.name not in KEEP:
            shutil.rmtree(p) if p.is_dir() else p.unlink()
    for p in (d / "pdfs").iterdir():
        if p.suffix.lower() != ".pdf":
            shutil.rmtree(p) if p.is_dir() else p.unlink()


def run(a):
    out = Path(a.out)
    tasks = {t["id"]: t for t in load_tasks()}
    # On Windows the npm shim `opencode` is a shell script; the runnable one is .cmd.
    exe = shutil.which("opencode.cmd") or shutil.which("opencode")
    if not exe:
        sys.exit("opencode not found on PATH")
    done = set()
    if (out / "results.jsonl").exists():
        for line in (out / "results.jsonl").read_text("utf8").splitlines():
            r = json.loads(line)
            if "error" not in r:
                done.add((r["task"], r["cond"]))
    for tid in a.tasks:
        t = tasks[tid]
        for cond in a.conds.split(","):
            if (tid, cond) in done:
                continue
            d = out / cond
            pdf = "pdfs/" + Path(t["pdf"]).name
            prompt = PROMPT.format(pdf=pdf, question=t["question"],
                                   extra=CWD_HINT if a.cwd_hint else "")
            # opencode.cmd (Windows) passes only the first line of an argument: one line.
            prompt = " ".join(prompt.split())
            start = time.time()
            log_at = log_size()
            # OpenCode takes its project from PWD (inherited from the calling shell), not
            # from the process's working directory: without --dir and PWD it ran in the
            # repository, with no opencode.json and so no restrictions.
            env = dict(os.environ, PWD=str(d.resolve()))
            p = subprocess.Popen(
                [exe, "run", "--pure", "--dir", str(d.resolve()), "--format", "json",
                 "-m", a.model, prompt],
                cwd=d, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                text=True, encoding="utf-8",
            )
            stop = None
            while True:
                try:
                    stdout, stderr = p.communicate(timeout=15)
                    break
                except subprocess.TimeoutExpired:
                    # On a quota error OpenCode retries for a long time: stop as soon as
                    # the log shows it, or at the time limit.
                    if QUOTA.search(log_since(log_at, a.model.split("/", 1)[-1])):
                        stop = "quota in the log"
                    elif time.time() - start > a.timeout:
                        stop = f"timeout after {a.timeout}s"
                    if not stop:
                        continue
                    # Killing opencode.cmd leaves opencode.exe holding the pipes
                    # (communicate never returns): kill the tree.
                    if os.name == "nt":
                        subprocess.run(["taskkill", "/T", "/F", "/PID", str(p.pid)],
                                       capture_output=True)
                    else:
                        p.kill()
                    stdout, stderr = p.communicate()
                    stderr = (stderr or "") + " " + stop
                    break
            events = []
            for line in stdout.splitlines():
                try:
                    events.append(json.loads(line))
                except json.JSONDecodeError:
                    pass
            # `pdftotext FILE out.txt` is allowed and writes into the sandbox: remove
            # whatever the run left, so the next task does not find another run's text.
            clean(d)
            raw = out / "raw"
            raw.mkdir(exist_ok=True)
            (raw / f"{tid}_{cond}.jsonl").write_text(stdout, "utf8")
            tok, tools = tokens_of(events)
            reply = text_of(events)
            m = re.findall(r"^\s*\**ANSWER:?\**\s*(.+?)\s*$", reply, re.M)
            rec = {
                "task": tid,
                "cond": cond,
                "model": a.model.split("/", 1)[-1],
                "answer": m[-1] if m else "",
                "tokens": tok["input"] + tok["output"] + tok["reasoning"] + tok["cache_read"],
                "token_parts": tok,
                "tools": "; ".join(tools),
                "tool_uses": len(tools),
                "seconds": round(time.time() - start),
                "exit": p.returncode,
            }
            n_denied, pdfsift_denied = denials(events)
            if n_denied:
                rec["denied_external"] = n_denied
                rec["denied_pdfsift"] = pdfsift_denied
            if a.cwd_hint:
                rec["cwd_hint"] = True
            # The quota error goes to OpenCode's log, not to the JSON events: a run that
            # hit it only times out. Look at the log lines this run wrote.
            quota = QUOTA.search(stdout + (stderr or "") + log_since(log_at, a.model.split("/", 1)[-1]))
            if p.returncode != 0 or not events or quota:
                rec["error"] = ("quota: " if quota else "") + (stderr or "")[-500:]
            with open(out / "results.jsonl", "a", encoding="utf8") as f:
                f.write(json.dumps(rec, ensure_ascii=False) + "\n")
            print(f"{tid} {cond}: {rec['answer'][:60]!r} tokens={rec['tokens']} tools={len(tools)}"
                  + (" ERROR" if "error" in rec else ""))
            if quota:
                sys.exit(f"free quota reached ({quota.group(0)}): stopping; rerun later, "
                         "finished tasks are skipped")


def audit(a):
    for f in sorted((Path(a.out) / "raw").glob("*.jsonl")):
        events = []
        for line in f.read_text("utf8").splitlines():
            try:
                events.append(json.loads(line))
            except json.JSONDecodeError:
                pass
        n, ps = denials(events)
        if n:
            print(f"{f.stem}: {n} refused, {ps} of them pdfsift")


if __name__ == "__main__":
    # Answers carry any character (`⁻`): a log redirected on Windows is cp1252 otherwise.
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("setup")
    s.add_argument("--out", required=True)
    s.add_argument("--pdfsift", required=True)
    s.add_argument("--pdfium", required=True)
    s.add_argument("--model", default="openrouter/nvidia/nemotron-3-ultra-550b-a55b:free")
    r = sub.add_parser("run")
    r.add_argument("--out", required=True)
    r.add_argument("--model", required=True)
    r.add_argument("--conds", default="C,S")
    r.add_argument("--timeout", type=int, default=600)
    r.add_argument("--cwd-hint", action="store_true",
                   help="tell the model the working directory (both conditions)")
    r.add_argument("tasks", nargs="+")
    d = sub.add_parser("denials", help="runs in DIR/raw with calls refused outside the sandbox")
    d.add_argument("--out", required=True)
    a = ap.parse_args()
    if a.cmd == "denials":
        audit(a)
    else:
        setup(a) if a.cmd == "setup" else run(a)

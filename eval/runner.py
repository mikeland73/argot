#!/usr/bin/env python3
"""Run loop of docs/evaluation.md section 6.

  python3 eval/runner.py --stage demo --arm fake-proto --model fake-p --set dev --trials 3
  python3 eval/runner.py demo            # two fake arms x 8 dev tasks x 3 trials, then score

One run = (stage, arm, task, model, trial) and lives at
  runs/<stage>/<arm>/<task>/<model>/<trial>/{events.jsonl, result.json, workspace.tar}
Runs are idempotent and resumable by path: an existing result.json is reused.

STUBS (clearly marked below; nothing here touches the network or needs a key):
  ContainerStub   step 1.  A temp directory.  No container, no network
                  isolation, no pristine toolchain image.
  ProxyStub       step 4.  Does not proxy anything: adapters hand it usage
                  blocks, it prices and logs them and enforces the budget.
  agents/cli_p.py, agents/cli_q.py   step 3.  Raise NotImplementedError.
  oracles/*       step 5.  Return "not_run"; a not-run oracle is treated as
                  clean and the result says oracles_stubbed = true.
"""
import argparse
import difflib
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import tomllib

EVAL = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, EVAL)
from agents import base, fake, cli_p, cli_q   # noqa: E402
from langs import adapter                      # noqa: E402
import oracles                                  # noqa: E402
import prereg                                   # noqa: E402

AGENTS = dict(fake.AGENTS)
AGENTS["cli-p"] = cli_p.CliP
AGENTS["cli-q"] = cli_q.CliQ
UNSCORED_STAGES = ("dev", "demo", "smoke")


def load_toml(path):
    with open(path, "rb") as f:
        return tomllib.load(f)


def load_tasks(set_name=None, tasks_dir=None):
    tasks_dir = tasks_dir or os.path.join(EVAL, "tasks")
    out = []
    for dp, dn, fs in os.walk(tasks_dir):
        dn.sort()
        if "task.toml" in fs:
            t = load_toml(os.path.join(dp, "task.toml"))
            t["_dir"] = dp
            if set_name is None or t.get("set") == set_name:
                out.append(t)
    return sorted(out, key=lambda t: t["id"])


def sha256_file(path):
    if not os.path.isfile(path):
        return None
    with open(path, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


class ContainerStub(object):
    """STUB for step 1 ("build the container, network off except the API
    proxy") and for the pristine toolchain container of the final check."""
    description = "STUB: plain temp directories; no container, no network isolation"

    def __init__(self):
        self.root = tempfile.mkdtemp(prefix="argot-run-")
        self.workspace = os.path.join(self.root, "workspace")
        os.makedirs(self.workspace)

    def pristine_copy(self):
        """Step 5: only the agent's source reaches the final check."""
        dst = os.path.join(self.root, "pristine")
        shutil.copytree(self.workspace, dst,
                        ignore=shutil.ignore_patterns("target", "__pycache__", "*.pyc", ".git"))
        return dst

    def close(self):
        shutil.rmtree(self.root, ignore_errors=True)


class ProxyStub(object):
    """STUB for step 4.  A real proxy sits between the agent CLI and the
    vendor API and reads the usage block of every response.  This one is
    handed usage blocks directly.  Pricing and budget enforcement are real."""

    def __init__(self, prices, model, budget, events_path):
        if model not in prices.get("models", {}):
            raise KeyError("model %r is not in prices.toml" % (model,))
        self.price = prices["models"][model]
        self.model = model
        self.budget = budget
        self.usd = 0.0
        self.usd_marginal = 0.0
        self.turns = 0
        self.tokens = {"input_uncached": 0, "cache_write": 0, "cache_read": 0, "output": 0}
        self.seq = 0
        self.t0 = time.time()
        self.f = open(events_path, "w")

    def event(self, type_, **kw):
        self.seq += 1
        rec = dict(kw, seq=self.seq, t=round(time.time() - self.t0, 3), type=type_)
        self.f.write(json.dumps(rec, sort_keys=True) + "\n")
        self.f.flush()

    def request(self, usage, latency_s=0.0):
        p = self.price
        usd = (usage.get("input_uncached", 0) * p["input_uncached"] +
               usage.get("cache_write", 0) * p["cache_write"] +
               usage.get("cache_read", 0) * p["cache_read"] +
               usage.get("output", 0) * p["output"]) / 1e6
        spec = (usage.get("spec_cache_read", 0) * p["cache_read"] +
                usage.get("spec_cache_write", 0) * p["cache_write"]) / 1e6
        self.usd += usd
        self.usd_marginal += usd - spec
        self.turns += 1
        for k in self.tokens:
            self.tokens[k] += usage.get(k, 0)
        self.event("request", model=self.model, usage=usage, usd=round(usd, 6),
                   usd_marginal=round(usd - spec, 6), latency_s=latency_s)
        if self.usd > self.budget["usd"]:
            raise base.BudgetExceeded("budget_usd")
        if self.turns >= self.budget["turns"]:
            raise base.BudgetExceeded("budget_turns")
        if time.time() - self.t0 > self.budget["seconds"]:
            raise base.BudgetExceeded("budget_seconds")

    def close(self):
        self.f.close()


def final_diff(seed_dir, pristine):
    """Unified diff of the final source against the mounted seed."""
    out = []
    names = set()
    for root in (seed_dir, pristine):
        if root and os.path.isdir(root):
            for dp, _dn, fs in os.walk(root):
                names |= {os.path.relpath(os.path.join(dp, f), root) for f in fs}

    def read(root, n):
        p = os.path.join(root, n) if root else None
        try:
            return open(p).read().splitlines(True) if p and os.path.isfile(p) else []
        except UnicodeDecodeError:
            return ["<binary>\n"]
    for n in sorted(names):
        out += difflib.unified_diff(read(seed_dir, n), read(pristine, n), "seed/" + n, "final/" + n)
    return "".join(out)


def run_one(stage, arm_id, arm, task, model, trial, runs_root=None, prices=None, force=False):
    """Steps 1-6 for one run.  -> result dict (also written to result.json)."""
    runs_root = runs_root or os.path.join(EVAL, "runs")
    out = os.path.join(runs_root, stage, arm_id, task["id"], model, str(trial))
    res_path = os.path.join(out, "result.json")
    if os.path.isfile(res_path) and not force:
        with open(res_path) as f:
            r = json.load(f)
        r["resumed"] = True
        return r
    if stage not in UNSCORED_STAGES:
        ok, diffs = prereg.verify()
        if not ok:
            raise RuntimeError("stage %r is scored: pre-registration lock missing or stale (%s)"
                               % (stage, "; ".join(diffs[:3])))
    os.makedirs(out, exist_ok=True)
    prices = prices or load_toml(os.path.join(EVAL, "prices.toml"))
    lang = adapter.Lang(arm["lang"])
    budget = task["budget"]
    t0 = time.time()

    # 1. build the container                                              [STUB]
    box = ContainerStub()
    proxy = ProxyStub(prices, model, budget, os.path.join(out, "events.jsonl"))
    res = {"stage": stage, "arm": arm_id, "task": task["id"], "model": model, "trial": trial,
           "lang": lang.id, "category": task.get("category"), "set": task.get("set"),
           "favours": task.get("favours"), "budget_usd": budget["usd"],
           "container": box.description, "prices_placeholder": bool(prices.get("placeholder")),
           "spec_sha256": sha256_file(os.path.join(lang.dir, "spec.md")),
           "toolchain_manifest_sha256": sha256_file(os.path.join(lang.dir, "manifest.toml")),
           "toolchain_tag": lang.m.get("tag")}
    try:
        # 2. mount the seed
        seed = os.path.join(task["_dir"], "seed", lang.id)
        res["seed_mounted"] = os.path.isdir(seed)
        if res["seed_mounted"]:
            shutil.copytree(seed, box.workspace, dirs_exist_ok=True)
        elif task.get("seeds"):
            res["inexpressible"] = "task needs a seed and none exists for %s" % lang.id

        # 3. start the agent CLI headless with the spec and the prompt
        spec_path = os.path.join(lang.dir, "spec.md")
        ctx = base.Context(
            workspace=box.workspace,
            prompt=open(os.path.join(task["_dir"], "prompt.md")).read(),
            spec=open(spec_path).read() if os.path.isfile(spec_path) else "",
            task=task, task_dir=task["_dir"], lang=lang, model=model, proxy=proxy,
            options=dict(arm.get("options", {}), trial=trial))
        end = "agent_exit"
        try:
            # 4. the proxy records every request and its usage block, and prices it
            AGENTS[arm["agent"]]().run(ctx)
        except base.BudgetExceeded as b:
            end = b.which
        except NotImplementedError as e:
            end = "agent_error"
            res["agent_error"] = str(e)
        proxy.event("end", reason=end)

        # 5. on exit or budget: pristine copy, check, hatch scan, hidden tests, oracles
        pristine = box.pristine_copy()
        chk = lang.check(pristine)
        hatches = lang.hatch_scan(pristine)
        ans = task["answer"]
        hidden = {"passed": 0, "total": 0}
        if ans["kind"] == "hidden_tests":
            cmd = ["sh", os.path.join(task["_dir"], ans["cmd"])] + lang.argv("run", pristine)
            p = subprocess.run(cmd, capture_output=True, text=True, timeout=600)
            try:
                hidden = json.loads(p.stdout.strip().splitlines()[-1])
            except (ValueError, IndexError):
                hidden = {"passed": 0, "total": 0, "error": (p.stderr or p.stdout)[-300:]}
            hidden["exit"] = p.returncode
            hidden_pass = p.returncode == 0
        else:
            hidden_pass = False
            hidden["error"] = "answer kind %r is not implemented (set_f1 / exact)" % ans["kind"]
        verdicts = {name: oracles.run(name, pristine, task, lang) for name in task.get("oracles", [])}
        oracles_clean = all(v["status"] in ("clean", "not_run") for v in verdicts.values())

        # 6. write result.json
        checker_accept = chk.verdict == "accept"
        ok = hidden_pass and checker_accept and oracles_clean and not hatches
        if ok:
            failure = "none"       # also when the budget ended the session: the source is what counts
        elif end != "agent_exit":
            failure = end
        elif hatches:
            failure = "escape_hatch"
        elif not checker_accept:
            failure = "checker_reject"
        elif not hidden_pass:
            failure = "hidden_tests"
        else:
            failure = "oracle"
        res.update({
            "end_reason": end, "turns": proxy.turns, "tokens": proxy.tokens,
            "cost_usd": round(proxy.usd, 6), "cost_usd_marginal": round(proxy.usd_marginal, 6),
            "checker_accept": checker_accept, "checker_codes": chk.codes,
            "hatch_hits": [list(h) for h in hatches],
            "hidden": hidden, "hidden_pass": hidden_pass,
            "oracle_verdicts": verdicts, "oracles_clean": oracles_clean,
            "oracles_stubbed": any(v["status"] == "not_run" for v in verdicts.values()),
            # M8(b): the checker rejects a program that passes everything else
            "m8b_checker_rejects_passing": bool(hidden_pass and oracles_clean and not checker_accept),
            "verified": bool(ok),
            "failure_class": failure,
            "final_diff": final_diff(seed if res["seed_mounted"] else None, pristine),
            "wall_seconds": round(time.time() - t0, 3)})
        with tarfile.open(os.path.join(out, "workspace.tar"), "w") as tar:
            tar.add(box.workspace, arcname="workspace")
    finally:
        proxy.close()
        box.close()
    with open(res_path, "w") as f:
        json.dump(res, f, indent=1, sort_keys=True)
        f.write("\n")
    return res


def run_matrix(stage, arm_ids, model, set_name, trials, runs_root=None, arms=None, tasks=None,
               prices=None):
    arms = arms or load_toml(os.path.join(EVAL, "arms.toml"))["arms"]
    tasks = tasks or load_tasks(set_name)
    out = []
    for a in arm_ids:
        arm = arms[a]
        if not arm.get("ready"):
            raise RuntimeError("arm %s is not ready: %s" % (a, arm.get("why", "")))
        for t in tasks:
            for trial in range(trials):
                out.append(run_one(stage, a, arm, t, model, trial, runs_root, prices))
    return out


def demo(runs_root=None, quiet=False):
    """FAKE end-to-end demonstration: two fake arms, 8 dev tasks, 3 trials."""
    import score
    runs_root = runs_root or os.path.join(EVAL, "runs")
    runs = run_matrix("demo", ["fake-baseline", "fake-proto"], "fake-p", "dev", 3, runs_root)
    res = score.summarize(score.load_runs(os.path.join(runs_root, "demo")),
                          ["fake-proto"], ["fake-baseline"],
                          {"fake-proto": {"passes_gates": True, "extra_guarantee": False}})
    res["WARNING"] = "FAKE agents and placeholder prices: these numbers mean nothing."
    if not quiet:
        print(json.dumps(res, indent=1, sort_keys=True))
        print("%d runs (%d resumed) under %s" % (len(runs), sum(1 for r in runs if r.get("resumed")),
                                                os.path.join(runs_root, "demo")))
    return res


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    if argv[:1] == ["demo"]:
        demo()
        return 0
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--stage", required=True)
    ap.add_argument("--arm", required=True, action="append")
    ap.add_argument("--model", required=True)
    ap.add_argument("--set", default="dev")
    ap.add_argument("--trials", type=int, default=3)
    ap.add_argument("--runs")
    a = ap.parse_args(argv)
    for r in run_matrix(a.stage, a.arm, a.model, a.set, a.trials, a.runs):
        print("%-14s %-22s %s trial %s  verified=%s  $%.4f  %s%s" % (
            r["arm"], r["task"], r["model"], r["trial"], r["verified"], r["cost_usd"],
            r["failure_class"], "  (resumed)" if r.get("resumed") else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())

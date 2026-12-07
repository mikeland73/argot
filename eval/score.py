#!/usr/bin/env python3
"""Scoring: M1, M2, the four-outcome decision rule and the power calculation
(docs/evaluation.md sections 1, 2, 4, 5).

M1  verified success = hidden tests pass AND pristine checker accepts AND
    oracles clean AND no escape hatch; divided by runs.
M2  per run   x = dollars spent if verified, else the run's budget cap
    per task  y = mean over trials of ln x
    endpoint  = mean over tasks of (y_prototype - y_baseline); ratio r = exp(.)
    CI        = percentile bootstrap over tasks, 10,000 resamples
    Holm      = across prototypes, on the bootstrap p-values (holm_levels).
                The decision intervals are simultaneous Bonferroni intervals
                (level 1 - alpha/m for every prototype), and decide() also
                requires the Holm rejection before it declares a cost win or
                a baseline win.  A prototype Holm did not reject can never
                win on an unadjusted interval.
    baseline  = the cheapest baseline arm for that model (lowest mean y)
    A task missing from an arm is charged at the cap, never excluded (§5),
    and so is every missing TRIAL: each (task, model) cell is expected to
    hold the same number of trials in every arm (expected_trials, by default
    the largest count any arm has for that cell).

  python3 eval/score.py RUNS_DIR --prototypes a,b --baselines c,d [--gates gates.json]
  python3 eval/score.py --power 0.6
"""
import argparse
import json
import math
import os
import random
import sys

RESAMPLES = 10000
ALPHA = 0.05
MARGIN = 1.25
TASK_CAP = 80


# -- loading ---------------------------------------------------------------
def load_runs(root):
    runs = []
    for d, _dn, fs in os.walk(root):
        if "result.json" in fs:
            with open(os.path.join(d, "result.json")) as f:
                r = json.load(f)
            if r.get("stage") != "stage0" and "task" in r:
                runs.append(r)
    runs.sort(key=lambda r: (r["arm"], r["model"], r["task"], r["trial"]))
    return runs


def verified(run):
    return bool(run.get("hidden_pass") and run.get("checker_accept") and
                run.get("oracles_clean") and not run.get("hatch_hits"))


# -- M1 ----------------------------------------------------------------------
def m1(runs):
    out = {}
    for r in runs:
        k = (r["arm"], r["model"])
        o = out.setdefault(k, {"runs": 0, "successes": 0})
        o["runs"] += 1
        o["successes"] += 1 if verified(r) else 0
    for o in out.values():
        o["rate"] = o["successes"] / o["runs"]
    return out


# -- M2 ----------------------------------------------------------------------
def run_charge(run, cost_key="cost_usd"):
    """Dollars charged to one run: its cost on verified success, else the cap."""
    cap = float(run["budget_usd"])
    if verified(run):
        return min(float(run[cost_key]), cap)
    return cap


def trial_counts(runs, model):
    """-> {(arm, task): number of trials with a result}"""
    n = {}
    for r in runs:
        if r["model"] == model:
            n[(r["arm"], r["task"])] = n.get((r["arm"], r["task"]), 0) + 1
    return n


def expected_trial_counts(runs, model, expected_trials=None):
    """-> {task: trials every arm is expected to have}.  expected_trials may
    be an int (the pre-registered trial count) or {task: int}; otherwise the
    largest count observed in any arm for that task."""
    n = trial_counts(runs, model)
    out = {}
    for (_arm, task), k in n.items():
        out[task] = max(out.get(task, 0), k)
    if isinstance(expected_trials, int):
        out = {t: max(expected_trials, k) for t, k in out.items()}
    elif expected_trials:
        out = {t: max(int(expected_trials.get(t, 0)), k) for t, k in out.items()}
    return out


def task_logcost(runs, arm, model, cost_key="cost_usd", expected=None, caps=None):
    """-> {task: mean over trials of ln(charge)}.  With expected ({task: n})
    a task with fewer than n results has each absent trial charged at the cap."""
    acc = {}
    for r in runs:
        if r["arm"] == arm and r["model"] == model:
            x = run_charge(r, cost_key)
            if x <= 0:
                raise ValueError("non-positive charge in %s/%s/%s" % (arm, r["task"], r["trial"]))
            acc.setdefault(r["task"], []).append(math.log(x))
    if expected:
        for t, v in acc.items():
            v.extend([math.log(caps[t])] * max(0, expected.get(t, 0) - len(v)))
    return {t: sum(v) / len(v) for t, v in acc.items()}


def missing_trials(runs, arm, model, expected):
    """-> {task: absent trial count} for the tasks the arm has any result for."""
    n = trial_counts(runs, model)
    return {t: expected[t] - n[(arm, t)] for t in sorted(expected)
            if (arm, t) in n and n[(arm, t)] < expected[t]}


def task_caps(runs, model):
    caps = {}
    for r in runs:
        if r["model"] == model:
            caps[r["task"]] = float(r["budget_usd"])
    return caps


def paired_diffs(y_proto, y_base, caps):
    """Differences y_proto - y_base over the union of tasks; a task missing
    from one arm is charged at the cap for that arm."""
    tasks = sorted(set(y_proto) | set(y_base))
    diffs, missing = [], []
    for t in tasks:
        a = y_proto.get(t)
        b = y_base.get(t)
        if a is None or b is None:
            missing.append(t)
        a = math.log(caps[t]) if a is None else a
        b = math.log(caps[t]) if b is None else b
        diffs.append(a - b)
    return tasks, diffs, missing


def bootstrap_means(diffs, resamples=RESAMPLES, seed=0):
    """Sorted bootstrap distribution of the mean, resampling tasks."""
    rng = random.Random(seed)
    n = len(diffs)
    out = [sum(rng.choices(diffs, k=n)) / n for _ in range(resamples)]
    out.sort()
    return out


def percentile_ci(sorted_means, alpha):
    b = len(sorted_means)
    lo = sorted_means[max(0, min(b - 1, int(math.floor(alpha / 2 * b))))]
    hi = sorted_means[max(0, min(b - 1, int(math.ceil((1 - alpha / 2) * b)) - 1))]
    return lo, hi


def bootstrap_p(sorted_means):
    """Two-sided p for H0: mean = 0, from the share of the bootstrap
    distribution on either side of zero."""
    b = len(sorted_means)
    le = sum(1 for m in sorted_means if m <= 0)
    ge = sum(1 for m in sorted_means if m >= 0)
    return min(1.0, max(2.0 * min(le, ge) / b, 1.0 / b))


def holm_levels(pvalues, alpha=ALPHA):
    """Holm step-down.  -> {name: (alpha_k, rejected)}.
    The k-th smallest p (k = 0..m-1) is tested at alpha / (m - k); testing
    stops at the first non-rejection, and every hypothesis from there on is
    not rejected.  alpha_k is reported for information only: intervals are
    NOT built at level 1 - alpha_k (the last hypothesis would get an
    unadjusted interval even when nothing was rejected)."""
    names = sorted(pvalues, key=lambda n: (pvalues[n], n))
    m = len(names)
    out = {}
    stopped = False
    for k, n in enumerate(names):
        a = alpha / (m - k)
        rej = (not stopped) and pvalues[n] <= a
        if not rej:
            stopped = True
        out[n] = (a, rej)
    return out


def m2(runs, prototypes, baselines, alpha=ALPHA, resamples=RESAMPLES, seed=0, cost_key="cost_usd",
       expected_trials=None):
    """-> {model: {"baseline": arm, "prototypes": {proto: {...}}}}

    Per prototype: "ci" is the decision interval, a Bonferroni interval at
    level 1 - alpha/m (m = prototypes scored on this model), so the m
    intervals hold simultaneously whatever Holm does.  "holm_reject" is the
    Holm step-down verdict on H0: ratio = 1."""
    models = sorted({r["model"] for r in runs})
    out = {}
    for model in models:
        caps = task_caps(runs, model)
        exp = expected_trial_counts(runs, model, expected_trials)
        ys = {a: task_logcost(runs, a, model, cost_key, exp, caps) for a in prototypes + baselines}
        base_means = {}
        for b in baselines:
            if ys[b]:
                full = [ys[b].get(t, math.log(caps[t])) for t in sorted(caps)]
                base_means[b] = sum(full) / len(full)
        if not base_means:
            continue
        base = min(sorted(base_means), key=lambda b: base_means[b])
        per, pvals, dists = {}, {}, {}
        for p in prototypes:
            if not ys[p]:
                continue
            tasks, diffs, missing = paired_diffs(ys[p], ys[base], caps)
            dist = bootstrap_means(diffs, resamples, seed)
            dists[p] = dist
            pvals[p] = bootstrap_p(dist)
            mean = sum(diffs) / len(diffs)
            sd = math.sqrt(sum((d - mean) ** 2 for d in diffs) / (len(diffs) - 1)) if len(diffs) > 1 else 0.0
            per[p] = {"n_tasks": len(tasks), "mean_log_diff": mean, "ratio": math.exp(mean),
                      "sigma_d": sd, "p": pvals[p], "tasks_charged_at_cap_as_missing": missing,
                      "trials_charged_at_cap_as_missing": missing_trials(runs, p, model, exp)}
        levels = holm_levels(pvals, alpha)
        a_bonf = alpha / max(1, len(per))
        for p in per:
            a_k, rej = levels[p]
            lo, hi = percentile_ci(dists[p], a_bonf)
            lo95, hi95 = percentile_ci(dists[p], alpha)
            per[p].update({"holm_alpha": a_k, "holm_reject": rej, "ci_alpha": a_bonf,
                           "ci": [math.exp(lo), math.exp(hi)],
                           "ci_unadjusted_95": [math.exp(lo95), math.exp(hi95)]})
        out[model] = {"baseline": base, "baseline_mean_log_cost": base_means, "prototypes": per,
                      "expected_trials": exp,
                      "baseline_trials_charged_at_cap_as_missing": missing_trials(runs, base, model, exp)}
    return out


# -- decision rule (§1) --------------------------------------------------------------
def decide(m2_result, gates, required_models=2):
    """gates: {proto: {"passes_gates": bool, "extra_guarantee": bool}}
    extra_guarantee = passes the gates for a guarantee class the baseline
    cannot claim (authority or contracts) and the D-authority tasks pass.
    -> {"overall": outcome, "per_prototype": {...}, "valid": bool}"""
    models = sorted(m2_result)
    protos = sorted({p for m in models for p in m2_result[m]["prototypes"]} | set(gates))
    per = {}
    for p in protos:
        g = gates.get(p, {})
        if not g.get("passes_gates"):
            per[p] = {"outcome": "unscored", "why": "failed or missing gates"}
            continue
        rows = [m2_result[m]["prototypes"][p] for m in models if p in m2_result[m]["prototypes"]]
        cis = [r["ci"] for r in rows]
        if len(cis) != len(models) or not cis:
            per[p] = {"outcome": "inconclusive", "why": "not run on every model"}
            continue
        los = [c[0] for c in cis]
        his = [c[1] for c in cis]
        # a claim that the ratio differs from 1 needs the Holm rejection too;
        # a missing flag counts as "not rejected"
        holm = all(r.get("holm_reject") is True for r in rows)
        if all(h < 1.0 for h in his) and holm:
            o, why = "wins_on_cost", "hi < 1.0 on every model and Holm rejects ratio = 1"
        elif all(h < MARGIN for h in his) and g.get("extra_guarantee"):
            o, why = "wins_on_guarantees", "hi < 1.25 on every model and an extra guarantee class passes its gates"
        elif all(l > 1.0 for l in los) and holm:
            o, why = "baseline_wins", "lo > 1.0 on every model and Holm rejects ratio = 1, no guarantee case"
        else:
            o, why = "inconclusive", "CI neither clears nor excludes the margins on every model"
        per[p] = {"outcome": o, "why": why, "ci_by_model": dict(zip(models, cis)),
                  "holm_reject_on_every_model": holm}
    outs = [v["outcome"] for v in per.values()]
    scored = [o for o in outs if o != "unscored"]
    if "wins_on_cost" in outs:
        overall = "wins_on_cost"
    elif "wins_on_guarantees" in outs:
        overall = "wins_on_guarantees"
    elif not scored:
        overall = "baseline_wins"           # no prototype passes the gates
    elif all(o == "baseline_wins" for o in scored):
        overall = "baseline_wins"
    else:
        overall = "inconclusive"
    valid = len(models) >= required_models
    return {"overall": overall, "per_prototype": per, "models": models, "valid": valid,
            "note": "" if valid else
            "NOT A DECISION: the rule requires both models P and Q; %d model(s) present." % len(models)}


# -- power (§4) ------------------------------------------------------------------------
def power_n(sigma_d, margin=MARGIN, cap=TASK_CAP):
    """n = (2.8 * sigma_d / ln margin)^2, capped; if capped, the ratio that is
    actually detectable with `cap` tasks."""
    n = (2.8 * sigma_d / math.log(margin)) ** 2
    need = int(math.ceil(n - 1e-9))
    used = min(need, cap)
    return {"sigma_d": sigma_d, "n_exact": n, "n_required": need, "n_used": used,
            "capped": need > cap,
            "detectable_ratio": math.exp(2.8 * sigma_d / math.sqrt(used)) if used else None}


# -- Stage 1 kill rules (§8) ---------------------------------------------------------------
def stage1_kill(runs, proto, baseline, model, inexpressible_tasks=()):
    m = m1(runs)
    reasons = []
    a, b = m.get((proto, model)), m.get((baseline, model))
    if a and b and a["rate"] < b["rate"] / 2:
        reasons.append("M1 %.2f below half of baseline %.2f" % (a["rate"], b["rate"]))
    caps = task_caps(runs, model)
    exp = expected_trial_counts(runs, model)
    _t, diffs, _m = paired_diffs(task_logcost(runs, proto, model, expected=exp, caps=caps),
                                 task_logcost(runs, baseline, model, expected=exp, caps=caps), caps)
    ratio = math.exp(sum(diffs) / len(diffs)) if diffs else float("nan")
    if ratio > 3.0:
        reasons.append("cost ratio %.2f above 3x" % ratio)
    if caps and len(set(inexpressible_tasks)) / len(caps) > 0.30:
        reasons.append("more than 30% of dev tasks inexpressible")
    return {"killed": bool(reasons), "reasons": reasons, "ratio": ratio}


def summarize(runs, prototypes, baselines, gates=None, seed=0, expected_trials=None):
    res = {"m1": {"%s/%s" % k: v for k, v in sorted(m1(runs).items())},
           "m2_loaded": m2(runs, prototypes, baselines, seed=seed, expected_trials=expected_trials)}
    if all("cost_usd_marginal" in r for r in runs):
        res["m2_marginal"] = m2(runs, prototypes, baselines, seed=seed, cost_key="cost_usd_marginal",
                                expected_trials=expected_trials)
    res["decision"] = decide(res["m2_loaded"], gates or {})
    for model, v in res["m2_loaded"].items():
        for p, d in v["prototypes"].items():
            d["power"] = power_n(d["sigma_d"])
    return res


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("runs", nargs="?")
    ap.add_argument("--prototypes", default="")
    ap.add_argument("--baselines", default="")
    ap.add_argument("--gates", help="JSON file {proto: {passes_gates, extra_guarantee}}")
    ap.add_argument("--trials", type=int, help="pre-registered trials per (task, model, arm); "
                    "absent trials are charged at the cap (default: the largest count any arm has)")
    ap.add_argument("--power", type=float, help="print the task count for this sigma_d and exit")
    a = ap.parse_args(argv)
    if a.power is not None:
        print(json.dumps(power_n(a.power), indent=1))
        return 0
    if not a.runs:
        ap.error("RUNS_DIR required")
    gates = json.load(open(a.gates)) if a.gates else {}
    runs = load_runs(a.runs)
    res = summarize(runs, [x for x in a.prototypes.split(",") if x],
                    [x for x in a.baselines.split(",") if x], gates, expected_trials=a.trials)
    res["n_runs"] = len(runs)
    print(json.dumps(res, indent=1, sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())

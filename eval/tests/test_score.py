import math
import unittest

import score


def run(arm, task, trial, cost, ok=True, model="P", cap=8.0, **kw):
    r = {"arm": arm, "task": task, "trial": trial, "model": model, "cost_usd": cost, "budget_usd": cap,
         "hidden_pass": ok, "checker_accept": True, "oracles_clean": True, "hatch_hits": []}
    r.update(kw)
    return r


def grid(arm, costs, model="P", fail=()):
    """costs: {task: [cost per trial]}"""
    return [run(arm, t, i, c, ok=(t, i) not in fail, model=model)
            for t, cs in sorted(costs.items()) for i, c in enumerate(cs)]


class M1(unittest.TestCase):
    def test_verified_needs_all_four_conditions(self):
        self.assertTrue(score.verified(run("a", "t", 0, 1.0)))
        self.assertFalse(score.verified(run("a", "t", 0, 1.0, ok=False)))
        self.assertFalse(score.verified(run("a", "t", 0, 1.0, checker_accept=False)))
        self.assertFalse(score.verified(run("a", "t", 0, 1.0, oracles_clean=False)))
        self.assertFalse(score.verified(run("a", "t", 0, 1.0, hatch_hits=[["unsafe", "main.rs", 3]])))

    def test_rate_is_successes_over_runs(self):
        runs = [run("a", "t1", 0, 1.0), run("a", "t1", 1, 1.0, ok=False), run("a", "t2", 0, 1.0),
                run("a", "t2", 1, 1.0, hatch_hits=[["x", "f", 1]])]
        self.assertEqual(score.m1(runs)[("a", "P")], {"runs": 4, "successes": 2, "rate": 0.5})


class M2KnownAnswers(unittest.TestCase):
    def test_constant_ratio(self):
        """Prototype costs exactly 0.8x the baseline in every run: r = 0.8,
        degenerate CI [0.8, 0.8]."""
        base = {"t%d" % i: [0.5 + 0.1 * i, 1.0 + 0.5 * i, 3.0] for i in range(10)}
        proto = {t: [c * 0.8 for c in cs] for t, cs in base.items()}
        res = score.m2(grid("base", base) + grid("proto", proto), ["proto"], ["base"])["P"]
        p = res["prototypes"]["proto"]
        self.assertEqual(res["baseline"], "base")
        self.assertAlmostEqual(p["ratio"], 0.8, places=12)
        self.assertAlmostEqual(p["ci"][0], 0.8, places=9)
        self.assertAlmostEqual(p["ci"][1], 0.8, places=9)
        self.assertEqual(p["n_tasks"], 10)

    def test_failure_is_charged_at_the_cap(self):
        """Two tasks, one trial.  Baseline: $2 and $2, both succeed.
        Prototype: $1 success; then a failure that spent $3 but is charged $8.
        d = [ln 0.5, ln 4]; mean = ln(2)/2; r = sqrt(2)."""
        runs = (grid("base", {"t1": [2.0], "t2": [2.0]}) +
                grid("proto", {"t1": [1.0], "t2": [3.0]}, fail={("t2", 0)}))
        p = score.m2(runs, ["proto"], ["base"])["P"]["prototypes"]["proto"]
        self.assertAlmostEqual(p["mean_log_diff"], math.log(2) / 2, places=12)
        self.assertAlmostEqual(p["ratio"], math.sqrt(2), places=12)
        self.assertAlmostEqual(p["sigma_d"], math.sqrt(((math.log(0.5) - math.log(2) / 2) ** 2) * 2), places=12)

    def test_success_is_never_charged_more_than_the_cap(self):
        self.assertEqual(score.run_charge(run("a", "t", 0, 9.5)), 8.0)
        self.assertEqual(score.run_charge(run("a", "t", 0, 0.5)), 0.5)
        self.assertEqual(score.run_charge(run("a", "t", 0, 0.5, ok=False)), 8.0)

    def test_per_task_value_is_mean_of_logs_over_trials(self):
        y = score.task_logcost(grid("a", {"t": [1.0, 4.0, 2.0]}, fail={("t", 2)}), "a", "P")
        self.assertAlmostEqual(y["t"], (math.log(1) + math.log(4) + math.log(8)) / 3, places=12)

    def test_missing_task_is_charged_at_cap_not_excluded(self):
        runs = grid("base", {"t1": [2.0], "t2": [2.0]}) + grid("proto", {"t1": [2.0]})
        p = score.m2(runs, ["proto"], ["base"])["P"]["prototypes"]["proto"]
        self.assertEqual(p["tasks_charged_at_cap_as_missing"], ["t2"])
        self.assertAlmostEqual(p["mean_log_diff"], (0 + math.log(8 / 2)) / 2, places=12)

    def test_missing_trial_is_charged_at_cap(self):
        """Review finding: baseline has 3 trials of t1 at $2; the prototype has
        ONE result at $1 and two trials that left no result.json.  It used to
        score 0.5; the two absent trials are charged $8 each:
        y_proto = (ln 1 + 2 ln 8) / 3, ratio = exp(y_proto - ln 2) = 2."""
        runs = grid("base", {"t1": [2.0, 2.0, 2.0]}) + grid("proto", {"t1": [1.0]})
        res = score.m2(runs, ["proto"], ["base"])["P"]
        p = res["prototypes"]["proto"]
        self.assertAlmostEqual(p["ratio"], 2.0, places=12)
        self.assertEqual(p["trials_charged_at_cap_as_missing"], {"t1": 2})
        self.assertEqual(res["baseline_trials_charged_at_cap_as_missing"], {})
        self.assertEqual(res["expected_trials"], {"t1": 3})

    def test_pre_registered_trial_count_binds_every_arm(self):
        """Both arms lost a trial: only the pre-registered count can know."""
        runs = grid("base", {"t1": [2.0, 2.0]}) + grid("proto", {"t1": [2.0, 2.0]})
        self.assertAlmostEqual(score.m2(runs, ["proto"], ["base"])["P"]["prototypes"]["proto"]["ratio"], 1.0)
        runs = grid("base", {"t1": [2.0, 2.0, 2.0]}) + grid("proto", {"t1": [2.0, 2.0]})
        res = score.m2(runs, ["proto"], ["base"], expected_trials=4)["P"]
        self.assertEqual(res["prototypes"]["proto"]["trials_charged_at_cap_as_missing"], {"t1": 2})
        self.assertEqual(res["baseline_trials_charged_at_cap_as_missing"], {"t1": 1})
        want = (2 * math.log(2) + 2 * math.log(8)) / 4 - (3 * math.log(2) + math.log(8)) / 4
        self.assertAlmostEqual(res["prototypes"]["proto"]["mean_log_diff"], want, places=12)
        k = score.stage1_kill(grid("base", {"t1": [1.0, 1.0, 1.0]}) + grid("p", {"t1": [1.0]}), "p", "base", "P")
        self.assertAlmostEqual(k["ratio"], 4.0, places=9)     # exp(2 ln 8 / 3), not 1.0
        self.assertTrue(k["killed"])

    def test_cheapest_baseline_is_chosen_per_model(self):
        runs = (grid("rust", {"t1": [4.0], "t2": [4.0]}) + grid("rust-plus", {"t1": [2.0], "t2": [2.0]}) +
                grid("proto", {"t1": [1.0], "t2": [1.0]}))
        res = score.m2(runs, ["proto"], ["rust", "rust-plus"])["P"]
        self.assertEqual(res["baseline"], "rust-plus")
        self.assertAlmostEqual(res["prototypes"]["proto"]["ratio"], 0.5, places=12)


class Bootstrap(unittest.TestCase):
    def test_ten_thousand_resamples_and_seeded(self):
        d = [0.1 * i - 0.3 for i in range(12)]
        a = score.bootstrap_means(d, seed=1)
        self.assertEqual(len(a), 10000)
        self.assertEqual(a, score.bootstrap_means(d, seed=1))
        self.assertNotEqual(a, score.bootstrap_means(d, seed=2))

    def test_ci_covers_the_normal_theory_interval_roughly(self):
        import random
        rng = random.Random(7)
        d = [rng.gauss(0.2, 0.6) for _ in range(57)]
        mean = sum(d) / len(d)
        sd = math.sqrt(sum((x - mean) ** 2 for x in d) / 56)
        lo, hi = score.percentile_ci(score.bootstrap_means(d), 0.05)
        self.assertAlmostEqual(lo, mean - 1.96 * sd / math.sqrt(57), delta=0.03)
        self.assertAlmostEqual(hi, mean + 1.96 * sd / math.sqrt(57), delta=0.03)

    def test_p_value_direction(self):
        self.assertLess(score.bootstrap_p(score.bootstrap_means([0.5 + 0.01 * i for i in range(20)])), 0.001)
        self.assertGreater(score.bootstrap_p(score.bootstrap_means([(-1) ** i * 0.5 for i in range(20)])), 0.5)


class Holm(unittest.TestCase):
    def test_step_down(self):
        lv = score.holm_levels({"a": 0.010, "b": 0.020, "c": 0.030})
        self.assertAlmostEqual(lv["a"][0], 0.05 / 3)
        self.assertAlmostEqual(lv["b"][0], 0.05 / 2)
        self.assertAlmostEqual(lv["c"][0], 0.05)
        self.assertEqual([lv[k][1] for k in "abc"], [True, True, True])

    def test_stops_at_first_non_rejection(self):
        lv = score.holm_levels({"a": 0.010, "b": 0.040, "c": 0.045})
        self.assertEqual([lv[k][1] for k in "abc"], [True, False, False])

    def test_correction_widens_the_interval(self):
        import random
        rng = random.Random(3)
        tasks = ["t%d" % i for i in range(30)]
        base = {t: [2.0] for t in tasks}
        runs = grid("base", base)
        for name, mu in (("p1", -0.5), ("p2", -0.4), ("p3", 0.0)):
            runs += grid(name, {t: [2.0 * math.exp(rng.gauss(mu, 0.5))] for t in tasks})
        res = score.m2(runs, ["p1", "p2", "p3"], ["base"])["P"]["prototypes"]
        self.assertEqual(len([p for p in res.values() if p["holm_alpha"] < 0.05]), 2)
        for p in res.values():      # every interval is the simultaneous alpha/3 one
            self.assertAlmostEqual(p["ci_alpha"], 0.05 / 3)
            self.assertLessEqual(p["ci"][0], p["ci_unadjusted_95"][0])
            self.assertGreaterEqual(p["ci"][1], p["ci_unadjusted_95"][1])
        self.assertLess(res["p3"]["ci"][0], res["p3"]["ci_unadjusted_95"][0])

    # review finding: the prototype Holm tested last got an unadjusted interval
    D_A = [-0.558, -0.426, 0.131, -0.057, -0.554, 0.382, 0.157, -0.399, -0.904, -0.626, 0.311, -0.446]
    D_B = [-0.742, -0.402, -0.086, -0.069, -0.036, -0.273, 0.063, -0.407, 0.184, -0.754, 0.366, -0.085]

    def review_runs(self):
        runs = []
        for model in ("P", "Q"):
            tasks = ["t%02d" % i for i in range(12)]
            runs += grid("base", {t: [1.0] for t in tasks}, model=model)
            runs += grid("A", {t: [math.exp(d)] for t, d in zip(tasks, self.D_A)}, model=model)
            runs += grid("B", {t: [math.exp(d)] for t, d in zip(tasks, self.D_B)}, model=model)
        return runs

    def test_no_cost_win_when_holm_rejects_nothing(self):
        res = score.m2(self.review_runs(), ["A", "B"], ["base"])
        a, b = res["P"]["prototypes"]["A"], res["P"]["prototypes"]["B"]
        # the situation the reviewer built: neither is rejected, B's unadjusted CI excludes 1
        self.assertEqual((a["holm_reject"], b["holm_reject"]), (False, False))
        self.assertLess(b["ci_unadjusted_95"][1], 1.0)
        self.assertGreaterEqual(b["ci"][1], 1.0)
        self.assertAlmostEqual(b["ci_alpha"], 0.025)
        d = score.decide(res, {"A": OK, "B": OK})
        self.assertEqual(d["overall"], "inconclusive")
        self.assertEqual({k: v["outcome"] for k, v in d["per_prototype"].items()},
                         {"A": "inconclusive", "B": "inconclusive"})

    def test_decide_refuses_a_cost_verdict_without_the_holm_rejection(self):
        for ci, want in (((0.6, 0.9), "wins_on_cost"), ((1.1, 1.6), "baseline_wins")):
            good = fake_m2({"a": {"P": ci, "Q": ci}})
            self.assertEqual(score.decide(good, {"a": OK})["overall"], want)
            bad = fake_m2({"a": {"P": ci, "Q": ci}}, holm={"Q": False})
            self.assertEqual(score.decide(bad, {"a": OK})["overall"], "inconclusive")
            missing = fake_m2({"a": {"P": ci, "Q": ci}}, holm={"Q": None})     # flag absent: not rejected
            self.assertEqual(score.decide(missing, {"a": OK})["overall"], "inconclusive")
        # the non-inferiority outcome does not claim ratio != 1 and does not need it
        g = fake_m2({"a": {"P": (0.9, 1.2), "Q": (0.9, 1.2)}}, holm={"P": False, "Q": False})
        self.assertEqual(score.decide(g, {"a": OKG})["overall"], "wins_on_guarantees")


def fake_m2(cis, holm=None):
    """cis: {proto: {model: (lo, hi)}}; holm: {model: True | False | None (flag absent)}"""
    out = {}
    for p, by in cis.items():
        for m, ci in by.items():
            row = {"ci": list(ci), "holm_reject": (holm or {}).get(m, True)}
            if row["holm_reject"] is None:
                del row["holm_reject"]
            out.setdefault(m, {"baseline": "base", "prototypes": {}})["prototypes"][p] = row
    return out


OK = {"passes_gates": True, "extra_guarantee": False}
OKG = {"passes_gates": True, "extra_guarantee": True}


class Decision(unittest.TestCase):
    def outcome(self, cis, gates):
        return score.decide(fake_m2(cis), gates)

    def test_wins_on_cost_needs_hi_below_one_on_both_models(self):
        self.assertEqual(self.outcome({"a": {"P": (0.7, 0.9), "Q": (0.8, 0.99)}}, {"a": OK})["overall"], "wins_on_cost")
        self.assertEqual(self.outcome({"a": {"P": (0.7, 0.9), "Q": (0.8, 1.01)}}, {"a": OK})["overall"], "inconclusive")

    def test_wins_on_guarantees(self):
        cis = {"a": {"P": (0.9, 1.2), "Q": (0.95, 1.24)}}
        self.assertEqual(self.outcome(cis, {"a": OKG})["overall"], "wins_on_guarantees")
        self.assertEqual(self.outcome(cis, {"a": OK})["overall"], "inconclusive")
        self.assertEqual(self.outcome({"a": {"P": (0.9, 1.2), "Q": (1.0, 1.25)}}, {"a": OKG})["overall"], "inconclusive")
        # lo > 1 but hi < 1.25 with the guarantee case is still a win on guarantees
        self.assertEqual(self.outcome({"a": {"P": (1.05, 1.2), "Q": (1.02, 1.2)}}, {"a": OKG})["overall"],
                         "wins_on_guarantees")

    def test_baseline_wins(self):
        self.assertEqual(self.outcome({"a": {"P": (1.1, 1.6), "Q": (1.05, 1.4)}}, {"a": OKG})["overall"], "baseline_wins")
        self.assertEqual(self.outcome({"a": {"P": (1.05, 1.2), "Q": (1.02, 1.2)}}, {"a": OK})["overall"], "baseline_wins")
        # no prototype passes the gates
        r = self.outcome({"a": {"P": (0.5, 0.6), "Q": (0.5, 0.6)}}, {"a": {"passes_gates": False}})
        self.assertEqual((r["overall"], r["per_prototype"]["a"]["outcome"]), ("baseline_wins", "unscored"))

    def test_inconclusive_is_not_baseline_wins(self):
        r = self.outcome({"a": {"P": (0.8, 1.4), "Q": (0.9, 1.3)}}, {"a": OKG})
        self.assertEqual(r["overall"], "inconclusive")
        r = self.outcome({"a": {"P": (1.1, 1.6), "Q": (0.9, 1.4)}}, {"a": OK})
        self.assertEqual(r["overall"], "inconclusive")
        r = self.outcome({"a": {"P": (1.1, 1.6), "Q": (1.1, 1.4)}, "b": {"P": (0.8, 1.4), "Q": (0.9, 1.3)}},
                         {"a": OK, "b": OK})
        self.assertEqual(r["overall"], "inconclusive")

    def test_best_prototype_decides(self):
        r = self.outcome({"a": {"P": (1.1, 1.6), "Q": (1.1, 1.4)}, "b": {"P": (0.6, 0.9), "Q": (0.7, 0.95)}},
                         {"a": OK, "b": OK})
        self.assertEqual(r["overall"], "wins_on_cost")
        self.assertEqual(r["per_prototype"]["a"]["outcome"], "baseline_wins")

    def test_one_model_is_flagged_as_not_a_decision(self):
        r = self.outcome({"a": {"P": (0.7, 0.9)}}, {"a": OK})
        self.assertFalse(r["valid"])
        self.assertIn("NOT A DECISION", r["note"])


class Power(unittest.TestCase):
    def test_illustration_from_the_doc(self):
        p = score.power_n(0.6)
        self.assertEqual(p["n_required"], 57)
        self.assertAlmostEqual(p["n_exact"], (2.8 * 0.6 / math.log(1.25)) ** 2)
        self.assertFalse(p["capped"])
        self.assertAlmostEqual(p["detectable_ratio"], math.exp(2.8 * 0.6 / math.sqrt(57)))

    def test_cap_reports_detectable_margin(self):
        p = score.power_n(1.0)
        self.assertEqual((p["n_required"], p["n_used"], p["capped"]), (158, 80, True))
        self.assertAlmostEqual(p["detectable_ratio"], math.exp(2.8 / math.sqrt(80)))
        self.assertGreater(p["detectable_ratio"], 1.25)


class Stage1Kill(unittest.TestCase):
    def test_rules(self):
        tasks = ["t%d" % i for i in range(8)]
        base = grid("base", {t: [1.0] for t in tasks})
        self.assertFalse(score.stage1_kill(base + grid("p", {t: [1.5] for t in tasks}), "p", "base", "P")["killed"])
        self.assertTrue(score.stage1_kill(base + grid("p", {t: [3.5] for t in tasks}), "p", "base", "P")["killed"])
        fail = {(t, 0) for t in tasks[:5]}
        k = score.stage1_kill(base + grid("p", {t: [1.0] for t in tasks}, fail=fail), "p", "base", "P")
        self.assertTrue(k["killed"])
        self.assertTrue(score.stage1_kill(base + grid("p", {t: [1.0] for t in tasks}), "p", "base", "P",
                                          inexpressible_tasks=tasks[:3])["killed"])


if __name__ == "__main__":
    unittest.main()

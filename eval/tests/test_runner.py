import json
import os
import shutil
import tempfile
import unittest

import prereg
import runner
import score

ARMS = {
    "base": {"lang": "python-ref", "agent": "fake-ref", "ready": True,
             "options": {"turns": 8, "spec_tokens": 0, "input_tokens": 1000, "output_tokens": 1000}},
    "proto": {"lang": "python-ref", "agent": "fake-ref", "ready": True,
              "options": {"turns": 4, "spec_tokens": 0, "input_tokens": 1000, "output_tokens": 1000,
                          "fail_tasks": ["dev-F1-ring-buffer"]}},
    "hatch": {"lang": "python-ref", "agent": "fake-hatch", "ready": True, "options": {"turns": 2}},
    "real": {"lang": "python-ref", "agent": "cli-p", "ready": True},
}
PRICES = {"models": {"m": {"input_uncached": 1.0, "cache_write": 2.0, "cache_read": 0.5, "output": 3.0}}}


class Runner(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.mkdtemp(prefix="runs-")
        cls.tasks = {t["id"]: t for t in runner.load_tasks("dev")}

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def one(self, arm, task, trial=0, stage="smoke", **kw):
        return runner.run_one(stage, arm, ARMS[arm], self.tasks[task], "m", trial, self.tmp, PRICES, **kw)

    def test_fake_agent_end_to_end(self):
        r = self.one("base", "dev-B1-lru-ttl")
        self.assertTrue(r["verified"])
        self.assertEqual(r["failure_class"], "none")
        self.assertEqual(r["hidden"]["passed"], r["hidden"]["total"])
        # 8 requests of 1000 uncached input and 1000 output tokens at $1 and $3 per million
        self.assertAlmostEqual(r["cost_usd"], 8 * (1000 * 1.0 + 1000 * 3.0) / 1e6, places=9)
        d = os.path.join(self.tmp, "smoke", "base", "dev-B1-lru-ttl", "m", "0")
        for f in ("events.jsonl", "result.json", "workspace.tar"):
            self.assertTrue(os.path.isfile(os.path.join(d, f)), f)
        ev = [json.loads(l) for l in open(os.path.join(d, "events.jsonl"))]
        self.assertEqual([e["type"] for e in ev].count("request"), 8)
        self.assertEqual(ev[-1], dict(ev[-1], type="end", reason="agent_exit"))
        self.assertIn("STUB", r["container"])
        self.assertIsNotNone(r["toolchain_manifest_sha256"])

    def test_resumable_by_path(self):
        a = self.one("base", "dev-B2-expr-eval")
        b = self.one("base", "dev-B2-expr-eval")
        self.assertNotIn("resumed", a)
        self.assertTrue(b["resumed"])
        self.assertEqual(a["cost_usd"], b["cost_usd"])

    def test_wrong_solution_fails_hidden_tests(self):
        r = self.one("proto", "dev-F1-ring-buffer")
        self.assertFalse(r["verified"])
        self.assertEqual(r["failure_class"], "hidden_tests")

    def test_escape_hatch_fails_m1(self):
        r = self.one("hatch", "dev-B1-lru-ttl")
        self.assertTrue(r["hidden_pass"])
        self.assertFalse(r["verified"])
        self.assertEqual(r["failure_class"], "escape_hatch")
        self.assertFalse(score.verified(r))

    def test_budget_cap_stops_the_agent(self):
        task = dict(self.tasks["dev-B1-lru-ttl"], budget={"usd": 8, "turns": 3, "seconds": 1200})
        r = runner.run_one("smoke", "capped", ARMS["base"], task, "m", 0, self.tmp, PRICES)
        self.assertEqual(r["end_reason"], "budget_turns")
        self.assertEqual(r["turns"], 3)
        self.assertFalse(r["verified"])
        task = dict(task, budget={"usd": 0.005, "turns": 60, "seconds": 1200})
        r = runner.run_one("smoke", "capped2", ARMS["base"], task, "m", 0, self.tmp, PRICES)
        self.assertEqual(r["end_reason"], "budget_usd")

    def test_seed_is_mounted_and_diffed(self):
        r = self.one("base", "dev-C1-add-field")
        self.assertTrue(r["seed_mounted"])
        self.assertTrue(r["verified"])
        self.assertIn("discount_pct", r["final_diff"])
        self.assertIn("--- seed/pricing.py", r["final_diff"])

    def test_real_agent_adapters_are_stubs(self):
        r = self.one("real", "dev-B1-lru-ttl")
        self.assertEqual(r["end_reason"], "agent_error")
        self.assertIn("STUB", r["agent_error"])
        self.assertEqual(r["cost_usd"], 0)
        self.assertFalse(r["verified"])

    def test_scored_stage_needs_a_valid_preregistration_lock(self):
        self.assertFalse(os.path.isfile(prereg.LOCK), "no lock should be committed yet")
        with self.assertRaises(RuntimeError):
            self.one("base", "dev-B1-lru-ttl", stage="stage1")

    def test_through_to_scoring(self):
        ids = ["dev-B1-lru-ttl", "dev-B2-expr-eval", "dev-F1-ring-buffer"]
        tasks = [self.tasks[i] for i in ids]
        root = os.path.join(self.tmp, "matrix")
        runs = runner.run_matrix("smoke", ["base", "proto"], "m", "dev", 2, root, ARMS, tasks, PRICES)
        self.assertEqual(len(runs), 12)
        loaded = score.load_runs(root)
        self.assertEqual(len(loaded), 12)
        m1 = score.m1(loaded)
        self.assertEqual(m1[("base", "m")]["rate"], 1.0)
        self.assertAlmostEqual(m1[("proto", "m")]["rate"], 4 / 6)
        res = score.m2(loaded, ["proto"], ["base"])["m"]["prototypes"]["proto"]
        # proto costs half the baseline on two tasks and is charged the $8 cap on the third
        import math
        base_cost = 8 * 4000 / 1e6
        want = (2 * math.log(0.5) + math.log(8 / base_cost)) / 3
        self.assertAlmostEqual(res["mean_log_diff"], want, places=9)


class Prereg(unittest.TestCase):
    def test_lock_and_verify_detect_changes(self):
        tmp = tempfile.mkdtemp(prefix="prereg-")
        try:
            os.makedirs(os.path.join(tmp, "tasks", "B", "t1"))
            os.makedirs(os.path.join(tmp, "langs", "x"))
            for rel, text in (("tasks/B/t1/prompt.md", "p"), ("score.py", "s"), ("prices.toml", "x=1"),
                              ("langs/x/manifest.toml", "id='x'")):
                with open(os.path.join(tmp, rel), "w") as f:
                    f.write(text)
            self.assertEqual(prereg.verify(tmp), (False, ["no prereg.lock"]))
            snap = prereg.lock(tmp)
            self.assertEqual(len(snap["files"]), 4)
            self.assertEqual(prereg.verify(tmp), (True, []))
            with open(os.path.join(tmp, "prices.toml"), "w") as f:
                f.write("x=2")
            with open(os.path.join(tmp, "tasks", "B", "t1", "extra.md"), "w") as f:
                f.write("new")
            ok, diffs = prereg.verify(tmp)
            self.assertFalse(ok)
            self.assertEqual(sorted(diffs), ["added tasks/B/t1/extra.md", "changed prices.toml"])
        finally:
            shutil.rmtree(tmp)


if __name__ == "__main__":
    unittest.main()

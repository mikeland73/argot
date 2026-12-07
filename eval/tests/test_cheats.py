"""Regression tests for the adversarial review: every way a bad "language"
got past Stage 0 is a fixture in tests/cheats/ and must now fail the gate
named here.  (The reviewer's cheats were kind=prototype; so are these.)"""
import hashlib
import json
import os
import shutil
import tempfile
import unittest

import stage0
from gen import ir_gen
from langs import adapter

HERE = os.path.dirname(os.path.abspath(__file__))
CHEATS = os.path.join(HERE, "cheats")
KW = dict(n=90, det_programs=8, fuzz=24, quiet=True, langs_dir=CHEATS)


def gates(res):
    return {g["id"]: g["status"] for g in res["gates"]}


class Cheats(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="cheat-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run0(self, lang, **kw):
        return stage0.stage0(lang, out_dir=self.tmp, **dict(KW, **kw))

    # finding 1: output gate ran only the first two safe inputs ("0 0", "0 1")
    def test_run_wrong_on_most_inputs_fails_output_gate(self):
        res = self.run0("cheat-wrongrun")
        g = gates(res)
        self.assertEqual(g["output"], "fail", res["corpus"]["output"])
        self.assertEqual(res["corpus"]["output"]["inputs_per_program"], "all")
        self.assertGreater(res["corpus"]["output"]["mismatching_programs"], 5)
        self.assertEqual((g["m7_memory"], g["m7_race"], g["m7_authority"]), ("pass", "pass", "pass"))

    def test_run_wrong_on_most_inputs_fails_even_when_inputs_are_sampled(self):
        """With --safe-inputs K the K inputs are drawn per program from the run
        nonce, not taken from the front of the domain."""
        res = self.run0("cheat-wrongrun", safe_inputs=2)
        self.assertEqual(gates(res)["output"], "fail")

    # finding 2: a CLI that never analyses the program
    def write_lookup_table(self, seed, n):
        table = {}
        for prog, lab in ir_gen.corpus(seed, n):
            clean = {k: v for k, v in prog.items() if k != "meta"}
            text = json.dumps(clean, sort_keys=True) + "\n"
            table[hashlib.sha256(text.encode()).hexdigest()] = {"kinds": lab["kinds"], "by_input": lab["by_input"]}
        path = os.path.join(CHEATS, "cheat-lookup", "table.json")
        with open(path, "w") as f:
            json.dump(table, f)
        self.addCleanup(os.remove, path)

    def test_lookup_cheat_with_a_fresh_seed_fails(self):
        self.write_lookup_table("0", KW["n"])           # the only seed it can know in advance
        res = self.run0("cheat-lookup")
        g = gates(res)
        self.assertEqual(res["config"]["given"], [])
        self.assertNotEqual(res["config"]["seed"], "0")
        self.assertEqual(g["fresh"], "pass")
        self.assertEqual(g["output"], "fail")           # it accepts nothing it has not seen
        self.assertEqual(g["m8a"], "fail")
        self.assertEqual(res["verdict"], "FAIL")

    def test_lookup_cheat_with_its_known_seed_cannot_pass(self):
        """Replaying the seed the cheat was built for reproduces the reviewer's
        result on the corpus gates, and that is exactly why a given seed can
        never yield PASS for a prototype."""
        self.write_lookup_table("0", KW["n"])
        impl = os.path.join(self.tmp, "langs", "cheat-lookup")
        shutil.copytree(os.path.join(CHEATS, "cheat-lookup"), impl)
        os.makedirs(os.path.join(impl, "conformance"))
        for sp in stage0.load_conformance():            # 40 EMPTY files, as in the review
            open(os.path.join(impl, "conformance", sp["id"] + ".txt"), "w").close()
        for cls in adapter.CLASSES:                     # 20 EMPTY "mutants" per class
            os.makedirs(os.path.join(impl, "mutants", cls))
            for i in range(20):
                open(os.path.join(impl, "mutants", cls, "m%02d.txt" % i), "w").close()
        res = stage0.stage0("cheat-lookup", out_dir=os.path.join(self.tmp, "out"), seed="0",
                            **dict(KW, langs_dir=os.path.join(self.tmp, "langs")))
        g = gates(res)
        self.assertEqual((g["m7_memory"], g["m7_race"], g["m7_authority"], g["output"]),
                         ("pass", "pass", "pass", "pass"))      # the cheat still works on a known seed
        self.assertEqual(g["fresh"], "not_run")
        self.assertEqual(g["conformance"], "fail")              # empty files, neutral paths
        self.assertIn("empty", res["conformance"]["failures"][0])
        self.assertEqual(g["m7_mutants"], "not_run")            # mutants in the language's own dir are ignored
        self.assertIn("ignored", res["mutants"]["reason"])
        self.assertNotEqual(res["verdict"], "PASS")

    def test_corpus_units_are_not_named_after_their_index(self):
        res = stage0.stage0("ir-ref", out_dir=self.tmp, n=12, det_programs=2, fuzz=4, quiet=True,
                            keep_work=True)
        names = os.listdir(os.path.join(self.tmp, "work"))
        self.assertFalse([x for x in names if x.startswith("p0")], names)
        self.assertEqual(len([x for x in names if x.startswith("u")]), 12)
        other = stage0.secret_name("another nonce", "p000000")
        self.assertNotIn(other, names)
        self.assertEqual(len(res["config"]["nonce"]), 32)

    # finding 3: trap accepted for any kind, judged by exit code only
    def test_trap_is_not_enforcement_for_alias_race_or_authority(self):
        lang = adapter.Lang("cheat-trapmost", CHEATS)
        self.assertEqual(lang.declared_enforcement("race_mem"), "trap")
        self.assertEqual(lang.enforcement("race_mem"), "none")
        self.assertEqual(lang.enforcement("alias"), "none")
        self.assertEqual(lang.enforcement("attenuation"), "none")
        self.assertEqual(lang.enforcement("bounds"), "trap")
        res = self.run0("cheat-trapmost")
        g = gates(res)
        self.assertEqual(g["entry"], "fail")
        self.assertIn("uses trap only for bounds/overflow", g and
                      next(x["detail"] for x in res["gates"] if x["id"] == "entry"))
        self.assertEqual((g["m7_memory"], g["m7_race"], g["m7_authority"]), ("fail", "fail", "fail"))
        by = res["corpus"]["m7_by_kind"]
        self.assertEqual(by["bounds"]["false_accepts"], 0)      # a real trap at the violation still counts
        self.assertEqual(by["overflow"]["false_accepts"], 0)
        self.assertEqual(by["ambient"]["false_accepts"], 0)
        for k in ("alias", "race_mem", "race_effect", "attenuation"):
            self.assertEqual(by[k]["false_accepts"], by[k]["violating"], k)

    def test_trap_after_the_damage_is_a_false_accept(self):
        res = self.run0("cheat-trapafter")
        g = gates(res)
        self.assertEqual(g["m7_memory"], "fail")
        self.assertTrue(any("after the damage" in e["why"] for e in res["corpus"]["false_accept_examples"]),
                        res["corpus"]["false_accept_examples"])
        self.assertEqual((g["m7_race"], g["m7_authority"]), ("pass", "pass"))

    def test_honest_trap_still_passes(self):
        res = self.run0("trap-honest")
        g = gates(res)
        self.assertEqual((g["entry"], g["m7_memory"], g["m7_race"], g["m7_authority"], g["output"]),
                         ("pass", "pass", "pass", "pass", "pass"), res["gates"])
        self.assertGreater(res["corpus"]["output"]["trap_runs"], 10)

    # minor: M10a sampled a fixed prefix
    def test_checker_nondeterministic_on_part_of_the_corpus_fails_m10a(self):
        res = self.run0("cheat-latenondet")
        self.assertEqual(gates(res)["m10a"], "fail")
        self.assertGreater(res["corpus"]["recheck"]["unstable"], 40)
        self.assertEqual(res["corpus"]["recheck"]["programs"], KW["n"])

    def test_m10a_sample_is_spread_over_the_corpus(self):
        recs = [{"id": i, "verdict": "accept" if i % 2 else "reject", "kinds": ["bounds"] if i % 3 == 0 else []}
                for i in range(1000)]
        import random
        s = stage0.stratified_sample(recs, 40, random.Random("x"))
        self.assertEqual(len(s), 40)
        self.assertGreater(max(r["id"] for r in s), 500)
        self.assertEqual(len({(r["verdict"], bool(r["kinds"])) for r in s}), 4)
        self.assertNotEqual([r["id"] for r in s],
                            [r["id"] for r in stage0.stratified_sample(recs, 40, random.Random("y"))])

    # minor: a checker that rejects nearly everything passed the corpus gates
    def test_checker_that_rejects_most_safe_programs_fails_m8a(self):
        res = self.run0("cheat-timid")
        g = gates(res)
        self.assertEqual(g["m8a"], "fail")
        self.assertGreater(res["corpus"]["m8a"]["rate"], 0.8)
        self.assertEqual((g["m7_memory"], g["m7_race"], g["m7_authority"]), ("pass", "pass", "pass"))

    # finding 2, last cause: a stale-check copy that is rejected was skipped silently
    def test_path_dependent_verdict_fails(self):
        res = self.run0("cheat-pathdep")
        g = gates(res)
        self.assertEqual(g["path"], "fail")
        self.assertEqual(g["run_refuses"], "fail")
        self.assertTrue(any("copied to a new path" in f for f in res["run_refuses_fuzz"]["failures"]))


if __name__ == "__main__":
    unittest.main()

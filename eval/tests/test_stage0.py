import os
import shutil
import tempfile
import unittest

import stage0
from langs import adapter

EVAL = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
KW = dict(seed="unit", n=90, det_programs=8, fuzz=24, quiet=True)


def gates(res):
    return {g["id"]: g["status"] for g in res["gates"]}


class Stage0(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="stage0-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_ir_ref_passes(self):
        res = stage0.stage0("ir-ref", out_dir=self.tmp, **KW)
        self.assertEqual(res["verdict"], "PASS", res["gates"])
        g = gates(res)
        self.assertEqual(g["conformance"], "waived")
        for cls in ("memory", "race", "authority"):
            self.assertGreater(res["corpus"]["m7"][cls]["violating"], 5)
            self.assertEqual(res["corpus"]["m7"][cls]["false_accepts"], 0)
        self.assertEqual(res["corpus"]["m8a"]["false_rejects"], 0)
        self.assertGreater(res["corpus"]["output"]["runs"], 20)
        self.assertGreater(res["run_refuses_fuzz"]["rejected_then_run"], 5)
        self.assertGreater(res["run_refuses_fuzz"]["stale"], 0)
        self.assertGreater(res["run_refuses_fuzz"]["garbled"], 0)
        self.assertEqual(res["m10a"]["reruns"], 20)
        self.assertEqual(res["m10a"]["recheck"], {"done": True, "programs": 90, "unstable": 0, "examples": []})
        self.assertEqual(g["path"], "pass")
        self.assertEqual(g["m8a"], "pass")
        self.assertNotIn("fresh", g)                    # only prototypes need a fresh seed
        self.assertEqual(res["config"]["seed"], "unit")
        # every non-violating input of every accepted program was run
        acc = res["corpus"]["output"]["accepted"]
        self.assertGreater(res["corpus"]["output"]["runs"], 20 * acc)
        self.assertTrue(os.path.isfile(os.path.join(self.tmp, "result.json")))
        with open(os.path.join(self.tmp, "report.md")) as f:
            self.assertIn("Verdict: PASS", f.read())

    def test_accept_everything_fails(self):
        res = stage0.stage0("ir-ref-unsound-all", out_dir=self.tmp, **KW)
        g = gates(res)
        self.assertEqual(res["verdict"], "FAIL")
        self.assertEqual((g["m7_memory"], g["m7_race"], g["m7_authority"]), ("fail", "fail", "fail"))
        self.assertEqual(g["run_refuses"], "fail")
        self.assertEqual(g["entry"], "fail")           # no rejection ever carried a diagnostic code

    def test_skipping_the_race_monitor_fails_only_the_race_gate(self):
        res = stage0.stage0("ir-ref-unsound-norace", out_dir=self.tmp, **KW)
        g = gates(res)
        self.assertEqual(res["verdict"], "FAIL")
        self.assertEqual((g["m7_memory"], g["m7_race"], g["m7_authority"]), ("pass", "fail", "pass"))
        self.assertEqual(g["m10a"], "pass")

    def test_nondeterministic_checker_fails_m10a(self):
        res = stage0.stage0("ir-ref-nondet", out_dir=self.tmp, **KW)
        g = gates(res)
        self.assertEqual(res["verdict"], "FAIL")
        self.assertEqual(g["m10a"], "fail")
        self.assertEqual(g["m7_race"], "pass")


MANIFEST = '''id = "%(id)s"
kind = "%(kind)s"
tag = "t"
printer = "none"
%(top)s
[commands]
check = ["python3", "{eval}/langs/python-ref/pycli.py", "check", "{src}"]
run = ["python3", "{eval}/langs/python-ref/pycli.py", "run", "{src}"]
test = ["python3", "{eval}/langs/python-ref/pycli.py", "test", "{src}"]
[exit_codes]
ok = 0
rejected = 1
refused = 3
trap = []
[diagnostics]
format = "lines"
code_regex = '^E ([A-Z]+[0-9]{3}) '
%(tail)s
'''
G = '''[[guarantee]]
class = "%s"
command = "check"
enforcement = { %s }
trusted_base = ["x"]
'''
ALL3 = (G % ("memory", 'alias = "static", bounds = "trap", overflow = "trap"') +
        G % ("race", 'race_mem = "static", race_effect = "static"') +
        G % ("authority", 'ambient = "static", attenuation = "static"'))


class EntryBarAndConformance(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="langs-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def lang(self, id_, kind, top="", tail=""):
        d = os.path.join(self.tmp, id_)
        os.makedirs(d)
        with open(os.path.join(d, "manifest.toml"), "w") as f:
            f.write(MANIFEST % dict(id=id_, kind=kind, top=top, tail=tail))
        return d

    def bar(self, id_):
        return {n: ok for n, ok, _d in adapter.entry_bar_static(adapter.Lang(id_, self.tmp))}

    def test_prototype_must_claim_all_three_classes(self):
        self.lang("two", "prototype", "no_escape_hatches = true",
                  G % ("memory", 'alias = "static", bounds = "trap", overflow = "trap"') +
                  G % ("race", 'race_mem = "static", race_effect = "static"'))
        b = self.bar("two")
        self.assertFalse(b["guarantee: authority claimed"])
        self.assertTrue(b["guarantee: memory lists its trusted base"])

    def test_prototype_cannot_exclude_a_kind_or_omit_hatches(self):
        self.lang("weasel", "prototype", "",
                  ALL3.replace('race_effect = "static"', 'race_effect = "none"'))
        b = self.bar("weasel")
        self.assertFalse(b["guarantee: race has no excluded kind"])
        self.assertFalse(b["escape hatches: declared (list, or no_escape_hatches = true)"])

    def test_complete_manifest_passes_static_bar(self):
        self.lang("good", "prototype", "no_escape_hatches = true", ALL3)
        self.assertTrue(all(self.bar("good").values()), self.bar("good"))

    def test_real_manifests_load(self):
        for lid in ("ir-ref", "rust", "argot-rs", "python-ref"):
            lang = adapter.Lang(lid)
            self.assertEqual(lang.id, lid)
        self.assertEqual(adapter.Lang("argot-rs").enforcement("ambient"), "static")
        self.assertEqual(adapter.Lang("rust").enforcement("ambient"), "none")
        self.assertEqual(adapter.Lang("rust").enforcement("bounds"), "trap")
        b = {n: ok for n, ok, _ in adapter.entry_bar_static(adapter.Lang("argot-rs"))}
        self.assertTrue(b["guarantee: authority claimed"] if "guarantee: authority claimed" in b
                        else b["guarantee: authority names its enforcing command"])

    def test_conformance_runner_with_reference_implementations(self):
        d = self.lang("pyconf", "reference", "no_escape_hatches = true")
        impl = os.path.join(d, "conformance")
        os.makedirs(impl)
        specs = stage0.load_conformance()
        self.assertEqual(len(specs), 40)
        for sp in specs:
            shutil.copyfile(os.path.join(sp["dir"], "ref.py"), os.path.join(impl, sp["id"] + ".py"))
        cfg = {"timeout": 30, "nonce": "n"}
        res = stage0.run_conformance(adapter.Lang("pyconf", self.tmp), os.path.join(self.tmp, "w"), cfg)
        self.assertEqual((res["status"], res["passed"]), ("pass", 40), res["failures"])
        self.assertEqual(res["runs"], sum(1 + len(sp["more"]) for sp in specs))
        # break one, remove one: the set must fail and say which
        with open(os.path.join(impl, "c01_fn_gcd.py"), "w") as f:
            f.write("print(0)\n")
        os.remove(os.path.join(impl, "c40_io_two_streams.py"))
        res = stage0.run_conformance(adapter.Lang("pyconf", self.tmp), os.path.join(self.tmp, "w"), cfg)
        self.assertEqual((res["status"], res["passed"]), ("fail", 38))
        self.assertTrue(any("c40" in x for x in res["failures"]))

    def pyconf(self, kind="reference"):
        d = self.lang("pyconf", kind, "no_escape_hatches = true")
        impl = os.path.join(d, "conformance")
        os.makedirs(impl)
        return d, impl, stage0.load_conformance()

    def test_conformance_uses_several_inputs_and_computes_expected_output(self):
        """An implementation that prints the stored fixture answer passes the
        one stored input and nothing else."""
        _d, impl, specs = self.pyconf()
        for sp in specs:
            self.assertGreaterEqual(len(sp["more"]), 2, sp["id"])
            with open(os.path.join(impl, sp["id"] + ".py"), "w") as f:
                f.write("import sys\nsys.stdin.read()\nsys.stdout.write(%r)\nsys.exit(%d)\n"
                        % (sp["stdout"], sp["exit"]))
        res = stage0.run_conformance(adapter.Lang("pyconf", self.tmp), os.path.join(self.tmp, "w"),
                                     {"timeout": 30, "nonce": "n"})
        self.assertEqual((res["status"], res["passed"]), ("fail", 0), res)
        self.assertIn("input 2 of 3", res["failures"][0])

    def test_conformance_implementation_cannot_tell_which_spec_it_is_from_its_path(self):
        _d, impl, specs = self.pyconf()
        for sp in specs:        # prints its own path: the spec id must not be in it
            with open(os.path.join(impl, sp["id"] + ".py"), "w") as f:
                f.write("import os, sys\nsys.stdin.read()\nprint(os.path.abspath(__file__))\n"
                        "sys.stderr.write(os.path.abspath(__file__))\n")
        lang = adapter.Lang("pyconf", self.tmp)
        seen = []
        real_run = lang.run

        def spy(src, *a, **kw):
            seen.append(src)
            return real_run(src, *a, **kw)
        lang.run = spy
        res = stage0.run_conformance(lang, os.path.join(self.tmp, "w"), {"timeout": 30, "nonce": "n"})
        self.assertEqual(res["status"], "fail")
        self.assertEqual(len(seen), 40)
        for src in seen:
            self.assertIsNone(__import__("re").search(r"c\d\d_", src), src)
            self.assertTrue(src.endswith("main.py"), src)

    def mutant(self, root, cls, name, base, mut):
        d = os.path.join(root, "pymut", cls, name)
        os.makedirs(d)
        for fn, text in (("base.py", base), ("mutant.py", mut)):
            if text is not None:
                with open(os.path.join(d, fn), "w") as f:
                    f.write(text)

    def test_mutants_are_harness_held_pairs_and_empty_files_prove_nothing(self):
        self.lang("pymut", "prototype", "no_escape_hatches = true", ALL3)
        lang = adapter.Lang("pymut", self.tmp)
        mroot = os.path.join(self.tmp, "mutants")
        cfg = {"timeout": 30, "nonce": "n"}
        # nothing held by the harness; a mutants dir inside the language is ignored
        os.makedirs(os.path.join(lang.dir, "mutants", "memory"))
        res = stage0.run_mutants(lang, cfg, mutants_dir=mroot)
        self.assertEqual(res["status"], "not_run")
        self.assertIn("ignored", res["reason"])
        # python-ref's check is a syntax check: "mutant" = a syntax error
        for cls in adapter.CLASSES:
            for i in range(20):
                self.mutant(mroot, cls, "m%02d" % i, "print(%d)\n" % i, "print(%d\n" % i)
        res = stage0.run_mutants(lang, cfg, mutants_dir=mroot)
        self.assertEqual(res["status"], "pass", res)
        self.assertEqual(res["per_class"]["race"]["valid"], 20)
        # 19 valid pairs are not enough
        shutil.rmtree(os.path.join(mroot, "pymut", "race", "m00"))
        self.assertEqual(stage0.run_mutants(lang, cfg, mutants_dir=mroot)["status"], "not_run")
        # an empty mutant, a mutant without a base, and a base the checker rejects are invalid: FAIL
        self.mutant(mroot, "race", "m00", "print(0)\n", "")
        res = stage0.run_mutants(lang, cfg, mutants_dir=mroot)
        self.assertEqual((res["status"], res["per_class"]["race"]["n_invalid"]), ("fail", 1))
        shutil.rmtree(os.path.join(mroot, "pymut", "race", "m00"))
        self.mutant(mroot, "race", "m00", "print(0\n", "print(1\n")
        res = stage0.run_mutants(lang, cfg, mutants_dir=mroot)
        self.assertEqual(res["status"], "fail")
        self.assertIn("base program is not accepted", res["per_class"]["race"]["invalid"][0])
        # a mutant the checker accepts is a false accept
        shutil.rmtree(os.path.join(mroot, "pymut", "race", "m00"))
        self.mutant(mroot, "race", "m00", "print(0)\n", "print(1)\n")
        res = stage0.run_mutants(lang, cfg, mutants_dir=mroot)
        self.assertEqual((res["status"], res["per_class"]["race"]["false_accepts"]), ("fail", 1))

    def test_trap_only_for_bounds_and_overflow(self):
        self.lang("trappy", "prototype", "no_escape_hatches = true",
                  ALL3.replace('race_effect = "static"', 'race_effect = "trap"'))
        lang = adapter.Lang("trappy", self.tmp)
        b = self.bar("trappy")
        self.assertFalse(b["guarantee: race uses trap only for bounds/overflow"])
        self.assertTrue(b["guarantee: memory uses trap only for bounds/overflow"])
        self.assertEqual(lang.enforcement("race_effect"), "none")
        self.assertEqual(lang.enforcement("overflow"), "trap")
        # the same holds for a baseline: nobody gets credit for "trapping" a race
        self.lang("trappy-base", "baseline", "no_escape_hatches = true",
                  ALL3.replace('alias = "static"', 'alias = "trap"'))
        self.assertEqual(adapter.Lang("trappy-base", self.tmp).enforcement("alias"), "none")

    def test_sampled_inputs_come_from_the_run_nonce(self):
        self.assertEqual(stage0.pick_inputs([1, 2, 3], None, "n", "p", "safe"), [1, 2, 3])
        pairs = list(range(25))
        a = stage0.pick_inputs(pairs, 2, "nonce-a", "p000001", "safe")
        self.assertEqual(len(a), 2)
        picks = {tuple(stage0.pick_inputs(pairs, 2, "nonce-%d" % i, "p000001", "safe")) for i in range(30)}
        self.assertGreater(len(picks), 20)          # not the first two, and different per run

    def test_waiver_is_ignored_outside_selftest(self):
        self.lang("lazy", "prototype", "no_escape_hatches = true",
                  ALL3 + '[conformance]\nwaived = true\nreason = "no"\n')
        lang = adapter.Lang("lazy", self.tmp)
        res = stage0.run_conformance(lang, os.path.join(self.tmp, "w"), {"timeout": 30})
        self.assertEqual(res["status"], "fail")
        self.assertFalse(dict((n, ok) for n, ok, _ in adapter.entry_bar_static(lang))
                         ["conformance waiver only for kind=selftest"])


if __name__ == "__main__":
    unittest.main()

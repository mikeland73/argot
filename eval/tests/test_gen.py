import json
import unittest

from gen import ir, ir_alt, ir_gen, ir_interp, selftest
from gen.ir import I, V, B, IDX, P, F


def prog(main_body, funcs=(), records=None):
    caps = [P("fs", ["cap", "fs"]), P("net", ["cap", "net"]), P("clock", ["cap", "clock"])]
    return {"records": records or {}, "inputs": 2, "domain": 5,
            "funcs": list(funcs) + [F("main", [P("in0", "int"), P("in1", "int")] + caps, None, main_body)]}


SWAP = F("swap2", [P("x", "int", "inout"), P("y", "int", "inout")], None,
         [["let", "t", "int", V("x")], ["set", V("x"), V("y")], ["set", V("y"), V("t")]])


def kinds(p):
    ir.validate(p)
    return ir_interp.label(p)["kinds"]


class HandWrittenPrograms(unittest.TestCase):
    """Known-answer labels for tiny programs written by hand."""

    def test_safe(self):
        p = prog([["letarr", "a", 5, I(1)], ["set", IDX(V("a"), V("in0")), I(7)],
                  ["print", B("+", IDX(V("a"), V("in0")), V("in1"))]])
        lab = ir_interp.label(p)
        self.assertEqual(lab["kinds"], [])
        self.assertEqual(lab["by_input"]["3 4"]["out"], "11\n")

    def test_bounds_only_on_some_inputs(self):
        p = prog([["letarr", "a", 4, I(1)], ["print", IDX(V("a"), V("in0"))]])
        lab = ir_interp.label(p)
        self.assertEqual(lab["kinds"], ["bounds"])
        self.assertIn("out", lab["by_input"]["3 0"])
        self.assertEqual(lab["by_input"]["4 0"]["viol"], [["memory", "bounds"]])

    def test_overflow(self):
        p = prog([["let", "x", "int", I(2147483647)], ["print", B("+", V("x"), V("in0"))]])
        lab = ir_interp.label(p)
        self.assertEqual(lab["kinds"], ["overflow"])
        self.assertIn("out", lab["by_input"]["0 0"])

    def test_alias_via_two_parameters(self):
        body = [["letarr", "a", 5, I(1)], ["call", "swap2", [IDX(V("a"), V("in0")), IDX(V("a"), I(2))]],
                ["print", IDX(V("a"), I(2))]]
        lab = ir_interp.label(prog(body, [SWAP]))
        self.assertEqual(lab["kinds"], ["alias"])
        self.assertEqual(sorted(k for k, v in lab["by_input"].items() if "viol" in v),
                         ["2 %d" % i for i in range(5)])

    def test_swap_distinct_is_safe_and_swaps(self):
        body = [["let", "x", "int", I(1)], ["let", "y", "int", I(2)], ["call", "swap2", [V("x"), V("y")]],
                ["print", V("x")], ["print", V("y")]]
        lab = ir_interp.label(prog(body, [SWAP]))
        self.assertEqual(lab["by_input"]["0 0"]["out"], "2\n1\n")

    def test_race_shared_write(self):
        body = [["letarr", "out", 2, I(0)], ["let", "s", "int", I(0)],
                ["par", "out", "k", 2, [["set", V("s"), B("+", V("s"), V("k"))]], V("k")]]
        self.assertEqual(kinds(prog(body)), ["race_mem"])

    def test_disjoint_task_writes_are_safe(self):
        body = [["letarr", "out", 3, I(0)], ["letarr", "aux", 3, I(0)],
                ["par", "out", "k", 3, [["set", IDX(V("aux"), V("k")), V("k")]], B("*", V("k"), I(2))],
                ["print", IDX(V("out"), I(2))], ["print", IDX(V("aux"), I(1))]]
        lab = ir_interp.label(prog(body))
        self.assertEqual(lab["kinds"], [])
        self.assertEqual(lab["by_input"]["0 0"]["out"], "4\n1\n")

    def test_race_on_effect(self):
        body = [["letarr", "out", 2, I(0)],
                ["par", "out", "k", 2, [["eff", "net_send", "net", [V("k")]]], V("k")]]
        self.assertEqual(kinds(prog(body)), ["race_effect"])

    def test_authority_ambient_and_attenuation(self):
        self.assertEqual(kinds(prog([["eff", "net_send", None, [I(1)]]])), ["ambient"])
        self.assertEqual(kinds(prog([["letcap", "d", ["ro", "fs"]], ["eff", "fs_write", "d", [I(0), I(1)]]])),
                         ["attenuation"])
        ok = prog([["eff", "fs_write", "fs", [I(0), I(5)]], ["print", ["effx", "fs_read", "fs", [I(0)]]]])
        self.assertEqual(ir_interp.label(ok)["by_input"]["0 0"]["out"], "5\n")

    def test_capability_must_be_passed_down(self):
        leaf = F("leaf", [P("v", "int")], None, [["eff", "fs_write", None, [I(0), V("v")]]])
        mid = F("mid", [P("nc", ["cap", "net"]), P("v", "int")], None, [["call", "leaf", [V("v")]]])
        p = prog([["if", B("==", V("in0"), I(3)), [["call", "mid", [["cap", "net"], I(1)]]], []]], [leaf, mid])
        lab = ir_interp.label(p)
        self.assertEqual(lab["kinds"], ["ambient"])
        self.assertEqual(len([1 for v in lab["by_input"].values() if "viol" in v]), 5)

    def test_violating_inputs_record_the_output_before_the_violation(self):
        p = prog([["letarr", "a", 4, I(1)], ["print", V("in1")], ["print", IDX(V("a"), V("in0"))],
                  ["print", I(99)]])
        lab = ir_interp.label(p)
        self.assertEqual(lab["by_input"]["4 2"], {"viol": [["memory", "bounds"]], "pre": "2\n"})
        self.assertEqual(lab["by_input"]["3 2"], {"out": "2\n1\n99\n"})

    def test_capability_flow_violations_are_not_visible_in_one_statement(self):
        """save and emit are innocent; relay forwards the wrong capability."""
        cap = lambda n: ["cap", n]
        save = F("save", [P("d", ["cap", "fs"]), P("slot", "int"), P("v", "int")], None,
                 [["eff", "fs_write", "d", [V("slot"), V("v")]]])
        fwd = F("relay", [P("dr", ["cap", "fs_ro"]), P("v", "int")], None,
                [["call", "save", [cap("dr"), I(0), V("v")]]])
        wrong = F("relay", [P("d", ["cap", "fs"]), P("nc", ["cap", "net"]), P("v", "int")], None,
                  [["call", "save", [cap("nc"), I(0), V("v")]]])
        ok = F("relay", [P("d", ["cap", "fs"]), P("nc", ["cap", "net"]), P("v", "int")], None,
               [["call", "save", [cap("d"), I(0), V("v")]]])
        self.assertEqual(kinds(prog([["letcap", "ro", ["ro", "fs"]], ["call", "relay", [cap("ro"), I(1)]]],
                                    [save, fwd])), ["attenuation"])
        self.assertEqual(kinds(prog([["call", "relay", [cap("fs"), cap("net"), I(1)]]], [save, wrong])),
                         ["attenuation"])
        self.assertEqual(kinds(prog([["call", "relay", [cap("fs"), cap("net"), I(1)]]], [save, ok])), [])
        from gen.printers import analysis
        self.assertTrue(analysis.facts(prog([["call", "relay", [cap("fs"), cap("net"), I(1)]]],
                                            [save, wrong]))["static_authority"])
        self.assertFalse(analysis.facts(prog([["call", "relay", [cap("fs"), cap("net"), I(1)]]],
                                             [save, ok]))["static_authority"])

    def test_validate_rejects_recursion_and_nested_par(self):
        rec = F("f", [P("x", "int")], "int", [["ret", ["callx", "f", [V("x")]]]])
        with self.assertRaises(ir.IRError):
            ir.validate(prog([["print", ["callx", "f", [I(1)]]]], [rec]))
        inner = ["par", "o", "j", 2, [], I(0)]
        with self.assertRaises(ir.IRError):
            ir.validate(prog([["letarr", "o", 2, I(0)], ["par", "o", "k", 2, [inner], I(0)]]))


class Generator(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.items = ir_gen.corpus("unit", 300)

    def test_deterministic(self):
        again = ir_gen.corpus("unit", 40, workers=1)
        self.assertEqual(json.dumps(again, sort_keys=True), json.dumps(self.items[:40], sort_keys=True))
        self.assertNotEqual(json.dumps(ir_gen.generate("other", 0)), json.dumps(self.items[0]))

    def test_steering(self):
        s = ir_gen.summary(self.items)
        self.assertTrue(0.4 <= s["violating"] / 300 <= 0.6, s)
        for c in ir.CLASSES:
            self.assertGreater(s["class:" + c], 20, s)
        for kind in ir.KIND_CLASS:
            self.assertGreater(s.get("kind:" + kind, 0), 5, s)
        self.assertGreater(s["viol_on_some_inputs_only"], 30, s)     # subtle, path-dependent
        self.assertEqual(s.get("intent_not_met", 0), 0, s)

    def test_safe_programs_carry_no_violating_helper(self):
        """Review finding: 70 of 1515 safe programs contained an uncalled
        swapat without the i != j guard.  Only the "ok" variant of any helper
        may exist in a safe program, and a violator has helpers for its own
        kind only."""
        for p, lab in self.items:
            v = p["meta"]["lib_variants"]
            if not lab["kinds"]:
                self.assertEqual(v, [], p["meta"])
            for f in p["funcs"]:
                if f["name"].startswith("swapat"):
                    self.assertTrue(lab["kinds"] == ["alias"] or "!=" in json.dumps(f["body"]), p["meta"])

    def test_authority_violations_include_capability_flow(self):
        from collections import Counter
        items = ir_gen.corpus("unit-authority", 900)
        c = Counter(p["meta"]["variant"] for p, _ in items if p["meta"]["variant"])
        for form in ("attenuation:fwd", "attenuation:wrong", "attenuation:deep", "ambient:deep3"):
            self.assertGreater(c[form], 0, c)
        # ambient is no longer "exactly: some effect has a null capability" seen from the cause:
        # the flow forms have no effect with a null capability or a forbidden op of its declared kind
        flow = [p for p, _ in items if p["meta"]["variant"] in ("attenuation:fwd", "attenuation:wrong")]
        from gen.ir import CAP_ALLOWS
        for p in flow:
            for f in p["funcs"]:
                kindof = {q["name"]: q["type"][1] for q in f["params"] if q["mode"] == "cap"}
                text = json.dumps(f["body"])
                self.assertNotIn(', null, [', text)
                for s in f["body"]:
                    if s[0] == "eff" and s[2] in kindof:
                        self.assertIn(s[1], CAP_ALLOWS[kindof[s[2]]], p["meta"])

    def test_all_valid(self):
        for p, _ in self.items:
            ir.validate(p)


class CrossCheck(unittest.TestCase):
    def test_no_disagreement(self):
        r = selftest.selftest("unit", 80, limit=200)
        self.assertEqual(r["disagreements"], 0, r)
        self.assertGreater(r["counts"]["pars_exhaustive"], 0)
        self.assertGreater(r["counts"]["race_confirmed_by_divergence"], 0)

    def test_selftest_catches_a_broken_monitor(self):
        """Label with one monitor switched off; the second method must object."""
        for off, key in (("race", "DISAGREE_race_missed_by_monitor"), ("alias", "DISAGREE"),
                         ("bounds", "DISAGREE"), ("authority", "DISAGREE")):
            found = 0
            for i in range(70):
                p, _ = ir_gen.generate("unit", i)
                broken = ir_interp.label(p, ir_interp.ALL_MONITORS - {off})
                c, _bad = selftest.check_program((p, broken), limit=60)
                found += sum(v for k, v in c.items() if k.startswith(key))
            self.assertGreater(found, 0, "switching off the %s monitor went unnoticed" % off)

    def test_alt_schedule_enumeration_is_exhaustive_for_small_pars(self):
        scheds, exhaustive = ir_alt.interleavings([2, 2], 500, None)
        self.assertTrue(exhaustive)
        self.assertEqual(len(scheds), 6)
        self.assertEqual(len(set(scheds)), 6)


if __name__ == "__main__":
    unittest.main()

import json
import os
import shutil
import subprocess
import tempfile
import unittest

from gen import ir_gen
from gen.printers import analysis, argot_rs, ir_json, rust


class Printers(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.items = ir_gen.corpus("printers", 120)
        cls.tmp = tempfile.mkdtemp(prefix="printers-")

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def test_ir_json_does_not_leak_ground_truth(self):
        for p, lab in self.items[:30]:
            em = ir_json.emit(p, lab, os.path.join(self.tmp, "ir", p["meta"]["id"]))
            text = open(em["src"]).read()
            for word in ("meta", "target", "intent", "violating", "label", "variant"):
                self.assertNotIn(word, text)
            self.assertEqual(json.loads(text)["funcs"], p["funcs"])

    def test_rust_emits_every_program(self):
        for p, lab in self.items:
            em = rust.emit(p, lab, os.path.join(self.tmp, "rs", p["meta"]["id"]))
            src = open(os.path.join(em["src"], "main.rs")).read()
            self.assertIn("#![forbid(unsafe_code)]", src)
            self.assertNotIn("unsafe {", src)
            self.assertEqual(src.count("{"), src.count("}"))
            self.assertIn(em["expect"]["check"], ("accept", "reject"))
            self.assertEqual(sorted(em["expect"]["handling"]), lab["kinds"])

    def test_rust_expectations_follow_the_documented_policy(self):
        for p, lab in self.items:
            e = rust.expectation(p, lab)
            if "alias" in lab["kinds"] or "race_mem" in lab["kinds"]:
                self.assertEqual(e["check"], "reject", p["meta"])
            if lab["kinds"] and set(lab["kinds"]) <= {"ambient", "attenuation", "bounds", "overflow"}:
                # natural safe Rust compiles these; they fail at run time or not at all
                if not analysis.facts(p)["borrow_conflict"] and not analysis.facts(p)["par_outer_write"]:
                    self.assertEqual(e["check"], "accept", p["meta"])

    def test_argot_rs_emits_a_crate_with_capability_types(self):
        seen_par = seen_cap = False
        for p, lab in self.items:
            d = os.path.join(self.tmp, "ars", p["meta"]["id"])
            em = argot_rs.emit(p, lab, d, {"argot_std_path": "/x/argot_std"})
            src = open(os.path.join(d, "src", "main.rs")).read()
            self.assertEqual(os.listdir(d), ["src"])        # the unit is exactly what the CLI reads
            self.assertIn("console.read_line()", src)
            self.assertIn("use argot_std::prelude::*;", src)
            self.assertIn("let root = root();", src)
            self.assertNotIn("world::", src)
            seen_par = seen_par or "par_map(" in src
            seen_cap = seen_cap or ": &DirRead" in src or ": &Net" in src
            if "ambient" in lab["kinds"] or "attenuation" in lab["kinds"] or "race_effect" in lab["kinds"]:
                self.assertEqual(em["expect"]["check"], "reject", p["meta"])
            if "ambient" in lab["kinds"]:
                self.assertIn("std::", src.split("fn main()")[0] + src)
        self.assertTrue(seen_par and seen_cap)

    @unittest.skipUnless(shutil.which("rustc"), "rustc not on PATH (run under `devbox run --` to include)")
    def test_rust_output_matches_reference_interpreter(self):
        cli = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "langs", "rust", "rustcli.py")
        n = 0
        for p, lab in self.items:
            if lab["kinds"] or n >= 4:
                continue
            em = rust.emit(p, lab, os.path.join(self.tmp, "rsrun", p["meta"]["id"]))
            if em["expect"]["check"] != "accept":
                continue
            key, want = next((k, v["out"]) for k, v in lab["by_input"].items() if "out" in v)
            r = subprocess.run(["python3", cli, "run", em["src"]], input=key + "\n", capture_output=True, text=True)
            self.assertEqual((r.returncode, r.stdout), (0, want), r.stderr[-500:])
            n += 1
        self.assertGreater(n, 0)


if __name__ == "__main__":
    unittest.main()

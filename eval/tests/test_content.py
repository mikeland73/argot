"""The conformance set and the dev task set."""
import json
import os
import re
import subprocess
import sys
import tomllib
import unittest
from collections import Counter

import runner
import stage0

EVAL = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BANNED = re.compile(r"\b(thread|threads|mutex|lock|locks|async|await|borrow|lifetime|capability|capabilities|"
                    r"trait|class|classes|pointer|closure|goroutine|channel|unsafe|struct|enum|generic|generics|"
                    r"par_map|rust|python|typescript|argot|monad|actor|atomic)\b", re.I)


class Conformance(unittest.TestCase):
    def test_forty_programs_in_the_entry_bar_categories(self):
        specs = stage0.load_conformance()
        self.assertEqual(len(specs), 40)
        cats = Counter(re.search(r"^Category: (.+)$", open(os.path.join(s["dir"], "spec.md")).read(), re.M).group(1)
                       for s in specs)
        self.assertEqual(set(cats), {"functions", "records and sum types", "collections", "strings", "errors",
                                     "modules", "one concurrency primitive", "an I/O boundary"})
        self.assertTrue(all(v >= 4 for v in cats.values()), cats)

    def test_reference_implementations_reproduce_expected_output(self):
        import shutil
        import tempfile
        for sp in stage0.load_conformance():
            cwd = tempfile.mkdtemp()
            try:
                if os.path.isdir(sp["files"]):
                    shutil.copytree(sp["files"], cwd, dirs_exist_ok=True)
                p = subprocess.run([sys.executable, os.path.join(sp["dir"], "ref.py")],
                                   input=sp["stdin"].encode("utf-8"), capture_output=True, cwd=cwd)
                self.assertEqual((p.stdout.decode("utf-8"), p.returncode), (sp["stdout"], sp["exit"]), sp["id"])
            finally:
                shutil.rmtree(cwd)

    def test_every_spec_has_extra_inputs_with_no_stored_answer(self):
        """Review finding: one fixed stdin per spec with the answer on disk."""
        for sp in stage0.load_conformance():
            self.assertGreaterEqual(len(sp["more"]), 2, sp["id"])
            self.assertEqual(sorted(os.listdir(os.path.join(sp["dir"], "more"))), ["1.stdin", "2.stdin"], sp["id"])
            import shutil
            import tempfile
            tmp = tempfile.mkdtemp()
            try:
                outs = [stage0.reference_output(sp, x, stage0.fresh_cwd(sp, tmp, "c%d" % i))
                        for i, x in enumerate([sp["stdin"]] + sp["more"])]
            finally:
                shutil.rmtree(tmp)
            self.assertEqual(outs[0], (sp["stdout"], sp["exit"]), sp["id"])
            self.assertEqual(len(set(outs)), 3, "%s: extra inputs must have different answers" % sp["id"])
            self.assertTrue(all(o[0] for o in outs), sp["id"])

    def test_c07_states_the_corner_order(self):
        text = open(os.path.join(EVAL, "conformance", "c07_rec_nested", "spec.md")).read()
        self.assertIn("in the order they were given", text)

    def test_known_answers(self):
        by = {s["id"]: s for s in stage0.load_conformance()}
        self.assertEqual(by["c01_fn_gcd"]["stdout"], "6\n1\n9\n25\n")
        self.assertEqual(by["c25_err_exit_status"]["exit"], 2)
        self.assertEqual(by["c23_str_utf8_lengths"]["stdout"], "5 5\n5 6\n3 9\n0 0\n")
        self.assertEqual(by["c33_par_chunk_sums"]["stdout"], "6 15 15 19\n55\n")


class DevTasks(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tasks = runner.load_tasks("dev")

    def test_eight_dev_tasks_with_required_fields(self):
        self.assertEqual(len(self.tasks), 8)
        for t in self.tasks:
            for k in ("id", "category", "set", "favours", "heldout", "sizes", "budget", "answer", "oracles"):
                self.assertIn(k, t, t["id"])
            self.assertEqual(t["budget"], {"usd": 8, "turns": 60, "seconds": 1200})
            self.assertEqual(t["answer"]["kind"], "hidden_tests")
            for f in ("prompt.md", "hidden/run.sh", "hidden/cases.jsonl", "hidden/ref/main.py"):
                self.assertTrue(os.path.isfile(os.path.join(t["_dir"], f)), (t["id"], f))

    def test_family_tags(self):
        fav = Counter(t["favours"] for t in self.tasks)
        self.assertEqual(fav["none"], 4)
        for fam in ("familiar-host", "graph-source", "proof-carrying", "capability-core"):
            self.assertEqual(fav[fam], 1, fav)

    def test_no_prompt_names_a_language_feature(self):
        for t in self.tasks:
            text = open(os.path.join(t["_dir"], "prompt.md")).read()
            self.assertIsNone(BANNED.search(text), (t["id"], BANNED.search(text)))
            self.assertIn("standard input", text)

    def test_reference_solutions_pass_hidden_tests(self):
        for t in self.tasks:
            p = subprocess.run(["sh", os.path.join(t["_dir"], "hidden", "run.sh"), sys.executable,
                                os.path.join(t["_dir"], "hidden", "ref", "main.py")], capture_output=True, text=True)
            s = json.loads(p.stdout)
            self.assertEqual(p.returncode, 0, (t["id"], s))
            self.assertGreaterEqual(s["total"], 30)
            self.assertEqual(s["passed"], s["total"])

    def test_every_task_has_hand_written_known_answers(self):
        for t in self.tasks:
            cases = [json.loads(l) for l in open(os.path.join(t["_dir"], "hidden", "cases.jsonl"))]
            self.assertGreaterEqual(sum(1 for c in cases if c.get("hand")), 2, t["id"])

    def test_hidden_tests_reject_wrong_and_unmodified_solutions(self):
        import tempfile
        with tempfile.NamedTemporaryFile("w", suffix=".py", delete=False) as f:
            f.write('import sys\nsys.stdin.read()\nprint("{}")\n')
        try:
            for t in self.tasks:
                p = subprocess.run(["sh", os.path.join(t["_dir"], "hidden", "run.sh"), sys.executable, f.name],
                                   capture_output=True, text=True)
                self.assertEqual(p.returncode, 1, t["id"])
        finally:
            os.remove(f.name)
        c1 = next(t for t in self.tasks if t["id"] == "dev-C1-add-field")
        p = subprocess.run(["sh", os.path.join(c1["_dir"], "hidden", "run.sh"), sys.executable,
                            os.path.join(c1["_dir"], "seed", "python-ref", "main.py")], capture_output=True, text=True)
        self.assertEqual(p.returncode, 1, "the unmodified seed must not pass")


if __name__ == "__main__":
    unittest.main()

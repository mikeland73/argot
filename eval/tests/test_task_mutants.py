"""Plausible wrong solutions that an adversarial review found passing the
hidden tests.  Each is the reference with one mistake patched in (old -> new
text in hidden/ref/main.py), or a whole program; each must now fail.  The
cases that kill them are in tasks/_lib/extra_cases.py and
tasks/B/dev-B3-graph-cycle/hidden/gen_cases.py."""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

EVAL = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TASKS = os.path.join(EVAL, "tasks")

PATCHES = [
    ("D/dev-D1-record-parser", "0x7f accepted as printable", "c > 0x7e", "c > 0x7f"),
    ("D/dev-D1-record-parser", "checksum records left out of the running sum",
     "        acc += sum(p)", "        if t != 3: acc += sum(p)"),
    ("D/dev-D2-path-confine", "control characters allowed", " or any(ord(c) < 32 for c in req)", ""),
    ("E/dev-E1-par-aggregate", "keys with total 0 dropped",
     "top = [", "totals = {k: v for k, v in totals.items() if v != 0}\ntop = ["),
    ("E/dev-E1-par-aggregate", "ties broken in UTF-16 order", 'kv[0].encode("utf-8")', 'kv[0].encode("utf-16-be")'),
    ("B/dev-B2-expr-eval", "tabs accepted as spaces", 'if c == " ":', 'if c in " \t":'),
    ("B/dev-B2-expr-eval", "unary plus accepted",
     '        if t == "-": take(); return ("neg", atom())',
     '        if t == "-": take(); return ("neg", atom())\n        if t == "+": take(); return atom()'),
]

RECURSIVE_TARJAN = r"""
import json, sys, heapq
d = json.load(sys.stdin); n = d["nodes"]
adj = [[] for _ in range(n)]
for a, b in d["edges"]: adj[a].append(b)
idx = [None]*n; low = [0]*n; on = [False]*n; st = []; c = [0]; cyc = set()
def dfs(v):
    idx[v] = low[v] = c[0]; c[0] += 1; st.append(v); on[v] = True
    for w in adj[v]:
        if idx[w] is None: dfs(w); low[v] = min(low[v], low[w])
        elif on[w]: low[v] = min(low[v], idx[w])
    if low[v] == idx[v]:
        comp = []
        while True:
            w = st.pop(); on[w] = False; comp.append(w)
            if w == v: break
        if len(comp) > 1 or v in adj[v]: cyc.update(comp)
for v in range(n):
    if idx[v] is None: dfs(v)
order = None
if not cyc:
    indeg = [0]*n
    for a in range(n):
        for b in adj[a]: indeg[b] += 1
    h = [v for v in range(n) if indeg[v] == 0]; heapq.heapify(h); order = []
    while h:
        v = heapq.heappop(h); order.append(v)
        for w in adj[v]:
            indeg[w] -= 1
            if indeg[w] == 0: heapq.heappush(h, w)
json.dump({"has_cycle": bool(cyc), "cycle_nodes": sorted(cyc), "order": order}, sys.stdout)
"""


def hidden(task, solution):
    p = subprocess.run(["sh", os.path.join(TASKS, task, "hidden", "run.sh"), sys.executable, solution],
                       capture_output=True, text=True)
    return p.returncode, json.loads(p.stdout)


class WrongSolutionsAreKilled(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="mut-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def test_patched_references_fail(self):
        for i, (task, what, old, new) in enumerate(PATCHES):
            with open(os.path.join(TASKS, task, "hidden", "ref", "main.py")) as f:
                src = f.read()
            self.assertEqual(src.count(old), 1, "%s: patch for %r no longer applies" % (task, what))
            path = os.path.join(self.tmp, "m%d.py" % i)
            with open(path, "w") as f:
                f.write(src.replace(old, new))
            rc, s = hidden(task, path)
            self.assertEqual(rc, 1, "%s: wrong solution survives (%s): %s" % (task, what, s))
            self.assertLess(s["passed"], s["total"])
            self.assertGreater(s["passed"], s["total"] // 2, "%s: the patch should be a subtle mistake" % what)

    def test_recursive_graph_solution_fails_the_deep_cases(self):
        """Review finding: the 20,000-vertex chain ran i+1 -> i, so a recursive
        Tarjan passed 36/36."""
        path = os.path.join(self.tmp, "b3.py")
        with open(path, "w") as f:
            f.write(RECURSIVE_TARJAN)
        rc, s = hidden("B/dev-B3-graph-cycle", path)
        self.assertEqual(rc, 1, s)
        self.assertEqual(s["total"], 41)
        self.assertEqual(s["passed"], 37, s)       # all but four of the five 50,000-vertex cases

    def test_extra_cases_are_all_installed(self):
        p = subprocess.run([sys.executable, os.path.join(TASKS, "_lib", "extra_cases.py"), "--check"],
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stdout)

    def test_c1_prompt_rules_out_whole_numbers_written_as_fractions(self):
        with open(os.path.join(TASKS, "C", "dev-C1-add-field", "prompt.md")) as f:
            self.assertIn("zero fractional part", f.read())
        with open(os.path.join(TASKS, "C", "dev-C1-add-field", "hidden", "cases.jsonl")) as f:
            import re
            self.assertIsNone(re.search(r"\d\.0+[,}\s]|\de\d", f.read()))


if __name__ == "__main__":
    unittest.main()

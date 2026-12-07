#!/usr/bin/env python3
"""Language-neutral hidden-test runner.

  hidden_runner.py <cases.jsonl> -- <argv that runs the solution>

Each case is {"in": <json>, "out": <json>}.  If a gen_cases.py sits next to
cases.jsonl, the cases its cases() yields are run as well.  The solution gets the input
document on stdin and must print one JSON document equal to "out" (compared
as parsed JSON, so key order and whitespace do not matter) and exit 0.
Prints one JSON summary line; exit 0 iff every case passes.
"""
import json
import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor


def main(argv):
    if "--" not in argv or argv.index("--") != 1 or len(argv) < 3:
        sys.stderr.write(__doc__)
        return 2
    cmd = argv[2:]
    passed, fails = 0, []
    with open(argv[0]) as f:
        cases = [json.loads(line) for line in f if line.strip()]
    gen = os.path.join(os.path.dirname(os.path.abspath(argv[0])), "gen_cases.py")
    if os.path.isfile(gen):         # large cases built at test time, see that file
        import importlib.util
        spec = importlib.util.spec_from_file_location("gen_cases", gen)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        cases += list(mod.cases())
    def one(c):
        try:
            p = subprocess.run(cmd, input=json.dumps(c["in"]), capture_output=True, text=True, timeout=20)
            if p.returncode:
                return "exit %d" % p.returncode
            return None if json.loads(p.stdout) == c["out"] else "wrong answer"
        except subprocess.TimeoutExpired:
            return "timeout"
        except ValueError:
            return "output is not JSON"
        except OSError as e:
            return "cannot run solution: %s" % e
    # cases are independent processes; run a few at a time
    with ThreadPoolExecutor(min(8, os.cpu_count() or 1)) as ex:
        results = list(ex.map(one, cases))
    for i, why in enumerate(results):
        if why is None:
            passed += 1
        elif len(fails) < 5:
            fails.append({"case": i, "why": why})
    print(json.dumps({"passed": passed, "total": len(cases), "failures": fails}))
    return 0 if passed == len(cases) and cases else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

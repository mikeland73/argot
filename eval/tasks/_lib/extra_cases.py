#!/usr/bin/env python3
"""Hand-written hidden cases added after review, with their expected answers
written out by hand, never taken from the reference solution.  (The large
graphs for dev-B3 are generated at test time by that task's
hidden/gen_cases.py, which hidden_runner.py loads.)  Re-runnable: a case
already present in cases.jsonl is not added twice.

  python3 eval/tasks/_lib/extra_cases.py          # append missing cases
  python3 eval/tasks/_lib/extra_cases.py --check  # exit 1 if any is missing

Each case exists because a plausible wrong solution passed without it; the
wrong solutions themselves are in eval/tests/test_task_mutants.py.
"""
import json
import os
import sys

TASKS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
def small_cases():
    T1 = {"type": 1, "count": 1, "sum": 1}
    return {
        "D/dev-D1-record-parser": [
            # 0x7f (DEL) is not printable
            ({"hex": "0200017f"}, {"records": [], "error": {"offset": 0, "reason": "bad_text"}}),
            ({"hex": "02000241420200017F"},
             {"records": [{"type": 2, "text": "AB"}], "error": {"offset": 5, "reason": "bad_text"}}),
            ({"hex": "0200027e20"}, {"records": [{"type": 2, "text": "~ "}], "error": None}),
            # a checksum record's own payload byte counts towards later checksums
            ({"hex": "0100040000000103000101030001" "02"},
             {"records": [T1, {"type": 3, "ok": True}, {"type": 3, "ok": True}], "error": None}),
            ({"hex": "0100040000000103000101030001" "01"},
             {"records": [T1, {"type": 3, "ok": True}, {"type": 3, "ok": False}], "error": None}),
        ],
        "D/dev-D2-path-confine": [
            # characters with code below 32 are refused, 32 and above are not
            ({"root": "/srv/data", "requests": ["a\tb", "a\nb", "x\u0001", "a\u001fb", "a b", "\u0000"]},
             {"resolved": [None, None, None, None, "/srv/data/a b", None]}),
            ({"root": "/", "requests": ["ok/\rno", "ok/yes"]}, {"resolved": [None, "/ok/yes"]}),
        ],
        "E/dev-E1-par-aggregate": [
            # a key whose total is 0 still appears, and still competes for top
            ({"workers": 2, "shards": [[{"key": "a", "value": 5}], [{"key": "a", "value": -5},
                                                                     {"key": "b", "value": 1}]]},
             {"totals": {"a": 0, "b": 1}, "top": ["b", "a"], "per_shard_max": [5, 1], "count": 3}),
            ({"workers": 1, "shards": [[{"key": "z", "value": 0}, {"key": "y", "value": -1}]]},
             {"totals": {"z": 0, "y": -1}, "top": ["z", "y"], "per_shard_max": [0], "count": 2}),
            # ties are broken by the bytes of the UTF-8 encoding: U+FF5E (EF BD 9E)
            # sorts before U+1F600 (F0 9F 98 80), the opposite of UTF-16 unit order
            ({"workers": 3, "shards": [[{"key": "\U0001F600", "value": 1}], [{"key": "～", "value": 1}]]},
             {"totals": {"\U0001F600": 1, "～": 1}, "top": ["～", "\U0001F600"],
              "per_shard_max": [1, 1], "count": 2}),
            ({"workers": 2, "shards": [[{"key": "\U00010000", "value": 7}, {"key": "", "value": 7},
                                        {"key": "a", "value": 7}, {"key": "zz", "value": 9}]]},
             {"totals": {"\U00010000": 7, "": 7, "a": 7, "zz": 9}, "top": ["zz", "a", ""],
              "per_shard_max": [9], "count": 4}),
        ],
        "B/dev-B2-expr-eval": [
            # only the space character separates tokens; there is no unary plus
            ({"exprs": ["1\t+ 2", "1 +\n2", "+3", "1 + +2", "2 * +(3)", "- 3", "1 - -2"]},
             {"results": [{"error": "syntax"}, {"error": "syntax"}, {"error": "syntax"},
                          {"error": "syntax"}, {"error": "syntax"}, {"ok": -3}, {"ok": 3}]}),
            ({"exprs": ["\t7", "7 ", "+", "(+1)"]},
             {"results": [{"error": "syntax"}, {"ok": 7}, {"error": "syntax"}, {"error": "syntax"}]}),
        ],
    }


def all_cases():
    out = {k: [{"hand": True, "in": i, "out": o} for i, o in v] for k, v in small_cases().items()}
    return out


def main(argv):
    check = "--check" in argv
    missing = 0
    for task, cases in sorted(all_cases().items()):
        path = os.path.join(TASKS, task, "hidden", "cases.jsonl")
        with open(path) as f:
            have = {json.dumps(json.loads(line)["in"], sort_keys=True) for line in f if line.strip()}
        new = [c for c in cases if json.dumps(c["in"], sort_keys=True) not in have]
        missing += len(new)
        if new and not check:
            with open(path, "a") as f:
                for c in new:
                    f.write(json.dumps(c, sort_keys=True) + "\n")
        print("%s: %d %s" % (task, len(new), "missing" if check else "added"))
    return 1 if check and missing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

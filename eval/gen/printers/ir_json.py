"""Printer for the built-in ir-ref language: the program is its own IR as
JSON.  The generator's intent (meta) and the labels are NOT written."""
import json
import os


def emit(prog, lab, outdir, opts=None):
    os.makedirs(outdir, exist_ok=True)
    path = os.path.join(outdir, "prog.json")
    clean = {k: v for k, v in prog.items() if k != "meta"}
    with open(path, "w") as f:
        json.dump(clean, f, sort_keys=True)
        f.write("\n")
    violating = any(v == "violating" for v in lab["label"].values())
    return {"src": path,
            "expect": {"check": "reject" if violating else "accept",
                       "why": "ir-ref runs the reference monitors on every input"}}

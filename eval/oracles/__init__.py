"""Language-independent oracles (evaluation.md section 6).  ALL STUBS.

Each oracle would observe a submitted solution through the common JSON
protocol and return a verdict.  The interface is fixed here so the runner and
result schema do not change when they are implemented:

  run(name, src_dir, task, lang) -> {"status": "clean" | "violation" | "not_run",
                                     "detail": str}
"""
from . import mutate, sched_fuzz, syscall_trace

ORACLES = {"syscall_trace": syscall_trace, "sched_fuzz": sched_fuzz, "mutate": mutate}


def run(name, src_dir, task, lang):
    if name not in ORACLES:
        return {"status": "not_run", "detail": "unknown oracle %r" % (name,)}
    return ORACLES[name].run(src_dir, task, lang)

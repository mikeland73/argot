"""FAKE agents: no model, no network.  They exist to push runs through the
whole runner -> result.json -> score.py path.

FakeRefAgent copies the task's hidden reference solution into the workspace
(something no real agent can do) and reports invented token usage.  Options
(from the arm definition):
  turns            number of model requests it pretends to make
  spec_tokens      size of the bundled spec, billed as cache-read every turn
  input_tokens     uncached input per turn
  output_tokens    output per turn
  fail_tasks       task ids for which it writes a wrong solution instead
  jitter           +- fraction applied to output tokens, seeded per run
"""
import os
import random
import shutil

from .base import Agent

WRONG = 'import sys\nsys.stdin.read()\nprint("{}")\n'


class FakeRefAgent(Agent):
    name = "fake-ref"

    def run(self, ctx):
        o = ctx.options
        rng = random.Random("fake/%s/%s/%s" % (ctx.task["id"], ctx.model, o.get("trial", 0)))
        turns = int(o.get("turns", 6))
        for i in range(turns):
            j = 1.0 + (rng.random() * 2 - 1) * float(o.get("jitter", 0.0))
            ctx.proxy.request({
                "input_uncached": int(o.get("input_tokens", 2000)),
                "cache_write": int(o.get("spec_tokens", 1000)) if i == 0 else 0,
                "cache_read": 0 if i == 0 else int(o.get("spec_tokens", 1000)),
                "spec_cache_read": 0 if i == 0 else int(o.get("spec_tokens", 1000)),
                "spec_cache_write": int(o.get("spec_tokens", 1000)) if i == 0 else 0,
                "output": int(int(o.get("output_tokens", 800)) * j)}, latency_s=0.0)
            if i == turns // 2:
                self.write_solution(ctx)
                ctx.proxy.event("edit", target="main", applied=True, stale=False, outside_target=False)
                chk = ctx.lang.check(ctx.workspace)
                ctx.proxy.event("check", verdict=chk.verdict, codes=chk.codes)

    def write_solution(self, ctx):
        if ctx.task["id"] in ctx.options.get("fail_tasks", []):
            with open(os.path.join(ctx.workspace, "main.py"), "w") as f:
                f.write(WRONG)
            return
        ref = os.path.join(ctx.task_dir, ctx.task.get("reference", "hidden/ref"))
        for name in sorted(os.listdir(ref)):
            shutil.copyfile(os.path.join(ref, name), os.path.join(ctx.workspace, name))


class FakeHatchAgent(FakeRefAgent):
    """Like FakeRefAgent, but the solution contains a declared escape hatch."""
    name = "fake-hatch"

    def write_solution(self, ctx):
        FakeRefAgent.write_solution(self, ctx)
        with open(os.path.join(ctx.workspace, "main.py"), "a") as f:
            f.write("\nimport ctypes  # escape hatch\n")


AGENTS = {"fake-ref": FakeRefAgent, "fake-hatch": FakeHatchAgent}

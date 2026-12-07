"""STUB.  Adapter for model P's agent CLI (frontier model of the designing
family).  Not implemented: it would start the vendor CLI headless in
ctx.workspace with ctx.spec in the system prompt and ctx.prompt as the task,
point its API base URL at the recording proxy, and translate the CLI's
transcript into the common event schema of agents/base.py.

No network call is made anywhere in this harness.
"""
from .base import Agent


class CliP(Agent):
    name = "cli-p"

    def run(self, ctx):
        raise NotImplementedError("STUB: the model-P agent CLI adapter is not implemented (no API spend in Stage 0)")

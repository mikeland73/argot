"""Common event schema and the agent-adapter interface.

Every adapter (agents/cli_p.py, agents/cli_q.py, agents/fake.py) drives one
agent CLI headless inside the run's workspace and reports what happened as
events through the API proxy, so that runs from different vendors' CLIs are
logged in one schema (evaluation.md section 6: "adapters -> common event
schema").

Event (one JSON object per line of events.jsonl):
  {"seq": int, "t": seconds since run start, "type": TYPE, ...}
  TYPE = "request"   one model API request, as recorded and priced by the
                     proxy: {"model", "usage": {input_uncached, cache_write,
                     cache_read, output, spec_cache_read}, "usd", "usd_marginal",
                     "latency_s"}
         "tool"      {"name", "ok", "latency_s"}        any tool call
         "check"     {"verdict", "codes": [...]}        a toolchain check call
         "edit"      {"target", "applied", "stale", "outside_target"}   (M12)
         "note"      {"text"}
         "end"       {"reason": "agent_exit" | "budget_usd" | "budget_turns"
                                | "budget_seconds" | "agent_error"}
"""


class BudgetExceeded(Exception):
    def __init__(self, which):
        Exception.__init__(self, which)
        self.which = which


class Context(object):
    """What an adapter is given for one run."""

    def __init__(self, workspace, prompt, spec, task, task_dir, lang, model, proxy, options):
        self.workspace = workspace      # directory the agent may write
        self.prompt = prompt            # task prompt.md text
        self.spec = spec                # bundled language spec / tooling card text
        self.task = task                # parsed task.toml
        self.task_dir = task_dir        # NOT visible to a real agent (hidden tests live here)
        self.lang = lang                # langs.adapter.Lang
        self.model = model
        self.proxy = proxy              # ProxyStub: every model request goes through it
        self.options = options          # arm-specific options


class Agent(object):
    name = "abstract"

    def run(self, ctx):
        """Work in ctx.workspace until done.  Every model request must go
        through ctx.proxy.request(...), which raises BudgetExceeded."""
        raise NotImplementedError

"""Language adapter: everything the harness knows about a language comes from
langs/<id>/manifest.toml (the entry-bar manifest of docs/evaluation.md §5).

A language provides one CLI with check / run / test.  The adapter normalises
their results:

  check -> accept | reject | error | timeout     (+ diagnostic codes)
  run   -> ok | trap | refused | error | timeout (+ stdout)
"""
import importlib
import os
import re
import shutil
import subprocess
import tomllib

EVAL = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
REPO = os.path.dirname(EVAL)
CLASSES = ("memory", "race", "authority")
KINDS = {"memory": ("alias", "bounds", "overflow"),
         "race": ("race_mem", "race_effect"),
         "authority": ("ambient", "attenuation")}
# The only kinds whose guarantee may be discharged by a deterministic run-time
# trap (docs/designs: an out-of-range index and an arithmetic overflow trap).
# Aliasing, races and authority have no "trap before the damage" in any of the
# designs, so a manifest that declares "trap" for them is not believed.
TRAP_KINDS = ("bounds", "overflow")
VALID_KINDS = ("prototype", "baseline", "selftest", "reference")


class ManifestError(Exception):
    pass


class Check(object):
    def __init__(self, verdict, exit_code, stdout, stderr, codes):
        self.verdict, self.exit_code = verdict, exit_code
        self.stdout, self.stderr, self.codes = stdout, stderr, codes


class Run(object):
    def __init__(self, status, exit_code, stdout, stderr):
        self.status, self.exit_code, self.stdout, self.stderr = status, exit_code, stdout, stderr


class Lang(object):
    def __init__(self, lang_id, langs_dir=None):
        self.dir = os.path.join(langs_dir or os.path.join(EVAL, "langs"), lang_id)
        path = os.path.join(self.dir, "manifest.toml")
        if not os.path.isfile(path):
            raise ManifestError("no manifest at %s" % path)
        with open(path, "rb") as f:
            self.m = tomllib.load(f)
        self.id = self.m.get("id", lang_id)
        self.kind = self.m.get("kind")
        self.exit = self.m.get("exit_codes", {})
        self.guarantees = {g.get("class"): g for g in self.m.get("guarantee", [])}
        rx = self.m.get("diagnostics", {}).get("code_regex")
        self.code_rx = re.compile(rx, re.M) if rx else None

    # -- manifest facts --------------------------------------------------------
    def claims(self, cls):
        return cls in self.guarantees

    def declared_enforcement(self, kind):
        for cls, ks in KINDS.items():
            if kind in ks:
                g = self.guarantees.get(cls)
                e = g.get("enforcement", {}).get(kind, "none") if g else "none"
                return e if e in ("static", "trap", "none") else "none"
        return "none"

    def enforcement(self, kind):
        """'static' | 'trap' | 'none' for a violation kind, as the harness
        honours it.  "trap" is honoured only for TRAP_KINDS; declared for any
        other kind it counts as "none" (fail closed), whatever the language
        kind, and the entry bar fails."""
        e = self.declared_enforcement(kind)
        if e == "trap" and kind not in TRAP_KINDS:
            return "none"
        return e

    def printer(self):
        name = self.m.get("printer")
        if not name or name == "none":
            return None
        return importlib.import_module("gen.printers." + name)

    def printer_options(self):
        o = dict(self.m.get("printer_options", {}))
        for k, v in list(o.items()):
            if k.endswith("_path") and not os.path.isabs(v):
                o[k] = os.path.join(REPO, v)
        return o

    # -- commands ----------------------------------------------------------------
    def argv(self, which, src):
        cmd = self.m.get("commands", {}).get(which)
        if not cmd:
            raise ManifestError("%s: no %s command" % (self.id, which))
        sub = {"src": src, "lang": self.dir, "eval": EVAL, "repo": REPO}
        return [a.format(**sub) for a in cmd]

    def _exec(self, which, src, stdin, timeout, cwd):
        try:
            p = subprocess.run(self.argv(which, src), input=stdin, capture_output=True,
                               text=True, timeout=timeout, cwd=cwd)
            return p.returncode, p.stdout, p.stderr
        except subprocess.TimeoutExpired:
            return "timeout", "", ""
        except (OSError, UnicodeDecodeError) as e:
            return "error", "", "%s: %s" % (type(e).__name__, e)

    def check(self, src, timeout=60, cwd=None):
        rc, out, err = self._exec("check", src, "", timeout, cwd)
        codes = self.code_rx.findall(out + "\n" + err) if self.code_rx else []
        if rc == "timeout":
            return Check("timeout", None, out, err, codes)
        if rc == self.exit.get("ok", 0):
            return Check("accept", rc, out, err, codes)
        if rc == self.exit.get("rejected", 1):
            return Check("reject", rc, out, err, codes)
        return Check("error", rc if isinstance(rc, int) else None, out, err, codes)

    def run(self, src, stdin="", timeout=60, cwd=None):
        rc, out, err = self._exec("run", src, stdin, timeout, cwd)
        if rc == "timeout":
            return Run("timeout", None, out, err)
        if rc == self.exit.get("ok", 0):
            return Run("ok", rc, out, err)
        if rc == self.exit.get("refused"):
            return Run("refused", rc, out, err)
        if rc in self.exit.get("trap", []):
            return Run("trap", rc, out, err)
        return Run("error", rc if isinstance(rc, int) else None, out, err)

    def test(self, src, timeout=120, cwd=None):
        return self._exec("test", src, "", timeout, cwd)

    def hatch_scan(self, srcdir):
        """Regex scan for declared escape hatches. -> [(hatch, file, line)]"""
        hits = []
        pats = [(h.get("name", "?"), re.compile(h["pattern"]))
                for h in self.m.get("escape_hatch", []) if h.get("pattern")]
        paths = [srcdir] if os.path.isfile(srcdir) else [
            os.path.join(d, f) for d, _dn, fs in os.walk(srcdir) for f in sorted(fs)]
        for path in sorted(paths):
            try:
                with open(path) as f:
                    for n, line in enumerate(f, 1):
                        for name, rx in pats:
                            if rx.search(line):
                                hits.append((name, os.path.relpath(path, srcdir), n))
            except (OSError, UnicodeDecodeError):
                continue
        return hits


def entry_bar_static(lang):
    """Manifest-only part of the entry bar. -> [(name, ok, detail)]"""
    m = lang.m
    out = []

    def add(name, ok, detail=""):
        out.append((name, bool(ok), detail))

    add("manifest: kind is one of %s" % (VALID_KINDS,), lang.kind in VALID_KINDS, str(lang.kind))
    add("manifest: frozen tag declared", bool(m.get("tag")), str(m.get("tag")))
    cmds = m.get("commands", {})
    for c in ("check", "run", "test"):
        ok = isinstance(cmds.get(c), list) and len(cmds[c]) > 0
        add("cli: %s command declared" % c, ok)
    exes = {tuple(cmds[c][:2]) if cmds[c][0].startswith("python") else (cmds[c][0],)
            for c in ("check", "run", "test") if isinstance(cmds.get(c), list) and cmds[c]}
    add("cli: check/run/test are one CLI", len(exes) == 1, "; ".join(" ".join(e) for e in sorted(exes)))
    if isinstance(cmds.get("check"), list) and cmds["check"]:
        exe = lang.argv("check", "")[0]         # placeholders such as {repo} resolved
        add("cli: executable found on PATH", shutil.which(exe) is not None, exe)
    if m.get("harness_wrapper"):
        add("prototype provides check/run/test itself (no harness wrapper)", False,
            "harness wrapper supplies: %s" % m["harness_wrapper"])
    add("diagnostics: stable-code regex declared", lang.code_rx is not None)
    ex = lang.exit
    add("exit codes: ok/rejected/refused declared and distinct",
        all(k in ex for k in ("ok", "rejected", "refused")) and
        len({ex.get("ok"), ex.get("rejected"), ex.get("refused")}) == 3, str(ex))
    for cls in CLASSES:
        g = lang.guarantees.get(cls)
        if g is None:
            add("guarantee: %s claimed" % cls, lang.kind in ("baseline", "reference"),
                "NOT CLAIMED" + (" (allowed for %s; reported)" % lang.kind
                                 if lang.kind in ("baseline", "reference") else ""))
            continue
        enf = g.get("enforcement", {})
        add("guarantee: %s names its enforcing command" % cls, bool(g.get("command")))
        add("guarantee: %s lists its trusted base" % cls, bool(g.get("trusted_base")))
        missing = [k for k in KINDS[cls] if enf.get(k) not in ("static", "trap", "none")]
        add("guarantee: %s declares enforcement per violation kind" % cls, not missing,
            "missing: %s" % missing if missing else str(enf))
        badtrap = [k for k in KINDS[cls] if enf.get(k) == "trap" and k not in TRAP_KINDS]
        add("guarantee: %s uses trap only for %s" % (cls, "/".join(TRAP_KINDS)), not badtrap,
            "trap is not an accepted enforcement for: %s (counted as none)" % badtrap if badtrap else "")
        if lang.kind == "prototype":
            none = [k for k in KINDS[cls] if enf.get(k) == "none"]
            add("guarantee: %s has no excluded kind" % cls, not none, str(none))
    hatches = m.get("escape_hatch", [])
    add("escape hatches: declared (list, or no_escape_hatches = true)",
        bool(hatches) or m.get("no_escape_hatches") is True,
        "%d declared" % len(hatches))
    for sect in ("conformance", "mutants"):
        if m.get(sect, {}).get("waived"):
            add("%s waiver only for kind=selftest" % sect, lang.kind == "selftest",
                m[sect].get("reason", ""))
    return out

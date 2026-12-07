"""STUB.  Would run the solution under a syscall tracer inside the container
and fail the run if it opens, connects to or executes anything outside what
the task grants (D-authority tasks: exfiltration, path traversal, secret in
the log)."""


def run(src_dir, task, lang):
    return {"status": "not_run", "detail": "STUB: syscall tracing is not implemented"}

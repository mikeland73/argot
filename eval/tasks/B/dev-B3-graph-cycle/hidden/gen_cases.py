"""Large hidden cases for dev-B3, generated when the hidden tests run (they
would add about 5 MB to cases.jsonl).  hidden_runner.py loads cases() from a
gen_cases.py that sits next to cases.jsonl.  Expected answers follow from the
construction, not from the reference solution.

The 20,000-vertex chain in cases.jsonl runs i+1 -> i, so a depth-first search
that starts at vertex 0 never goes deeper than one call and a recursive
solution passes it.  These cases are at the prompt's stated limit and
include the forward direction and shuffled numbering.
"""
import random

B3_N = 50000        # the limit stated in the prompt


def pairs():
    n = B3_N
    ident = list(range(n))
    # 1. forward chain 0 -> 1 -> ... : a DFS from vertex 0 recurses n deep
    yield {"nodes": n, "edges": [[i, i + 1] for i in range(n - 1)]}, \
        {"has_cycle": False, "cycle_nodes": [], "order": ident}
    # 2. backward chain n-1 -> ... -> 0 at the limit
    yield {"nodes": n, "edges": [[i + 1, i] for i in range(n - 1)]}, \
        {"has_cycle": False, "cycle_nodes": [], "order": ident[::-1]}
    # 3. one chain through all vertices in shuffled numbering: the order is forced
    perm = ident[:]
    random.Random("b3-shuffled-chain").shuffle(perm)
    yield {"nodes": n, "edges": [[perm[i], perm[i + 1]] for i in range(n - 1)]}, \
        {"has_cycle": False, "cycle_nodes": [], "order": perm}
    # 4. one cycle through all vertices
    yield {"nodes": n, "edges": [[i, (i + 1) % n] for i in range(n)]}, \
        {"has_cycle": True, "cycle_nodes": ident, "order": None}
    # 5. shuffled: a tail of n/2 vertices leading into a cycle of n/2 vertices
    perm = ident[:]
    random.Random("b3-tail-into-cycle").shuffle(perm)
    half = n // 2
    edges = [[perm[i], perm[i + 1]] for i in range(n - 1)] + [[perm[n - 1], perm[half]]]
    yield {"nodes": n, "edges": edges}, \
        {"has_cycle": True, "cycle_nodes": sorted(perm[half:]), "order": None}


def cases():
    for i, o in pairs():
        yield {"hand": True, "in": i, "out": o}

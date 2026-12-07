import heapq, json, sys
d = json.load(sys.stdin)
n = d["nodes"]
adj = [[] for _ in range(n)]
radj = [[] for _ in range(n)]
selfloop = [False] * n
for a, b in d["edges"]:
    adj[a].append(b); radj[b].append(a)
    if a == b: selfloop[a] = True
# Kosaraju, iterative
seen = [False] * n
post = []
for s in range(n):
    if seen[s]: continue
    seen[s] = True
    st = [(s, 0)]
    while st:
        v, i = st.pop()
        if i < len(adj[v]):
            st.append((v, i + 1))
            w = adj[v][i]
            if not seen[w]:
                seen[w] = True; st.append((w, 0))
        else:
            post.append(v)
comp = [-1] * n
size = []
for s in reversed(post):
    if comp[s] != -1: continue
    c = len(size); size.append(0)
    comp[s] = c
    st = [s]
    while st:
        v = st.pop(); size[c] += 1
        for w in radj[v]:
            if comp[w] == -1:
                comp[w] = c; st.append(w)
cyc = [v for v in range(n) if size[comp[v]] > 1 or selfloop[v]]
order = None
if not cyc:
    indeg = [0] * n
    for a in range(n):
        for b in adj[a]: indeg[b] += 1
    h = [v for v in range(n) if indeg[v] == 0]
    heapq.heapify(h)
    order = []
    while h:
        v = heapq.heappop(h); order.append(v)
        for w in adj[v]:
            indeg[w] -= 1
            if indeg[w] == 0: heapq.heappush(h, w)
json.dump({"has_cycle": bool(cyc), "cycle_nodes": cyc, "order": order}, sys.stdout)

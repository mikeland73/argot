import json, sys
d = json.load(sys.stdin)
cap, ttl = d["capacity"], d["ttl"]
order = []            # keys, least recently used first
val, born = {}, {}
res = []
t = 0
def purge(t):
    for k in [k for k in order if t - born[k] >= ttl]:
        order.remove(k); del val[k]; del born[k]
for op in d["ops"]:
    t = op["t"]; k = op["key"]
    purge(t)
    if op["op"] == "put":
        if k in val:
            order.remove(k)
        elif len(order) == cap:
            old = order.pop(0); del val[old]; del born[old]
        order.append(k); val[k] = op["value"]; born[k] = t
    else:
        if k in val:
            order.remove(k); order.append(k); res.append(val[k])
        else:
            res.append(None)
json.dump({"results": res, "final_keys": order}, sys.stdout)

import json, sys
from concurrent.futures import ThreadPoolExecutor
d = json.load(sys.stdin)
def work(shard):
    t = {}
    for m in shard:
        t[m["key"]] = t.get(m["key"], 0) + m["value"]
    return t, (max(m["value"] for m in shard) if shard else None), len(shard)
with ThreadPoolExecutor(max(1, d["workers"])) as ex:
    parts = list(ex.map(work, d["shards"]))
totals = {}
for t, _mx, _n in parts:
    for k, v in t.items():
        totals[k] = totals.get(k, 0) + v
top = [k for k, _ in sorted(totals.items(), key=lambda kv: (-kv[1], kv[0].encode("utf-8")))[:3]]
json.dump({"totals": totals, "top": top, "per_shard_max": [p[1] for p in parts],
           "count": sum(p[2] for p in parts)}, sys.stdout)

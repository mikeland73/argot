import sys
lines = sys.stdin.read().split("\n")
table = dict(kv.split("=", 1) for kv in lines[0].split())
def lookup(k):
    return table.get(k)
for k in lines[1:]:
    if k == "":
        continue
    v = lookup(k)
    print("none" if v is None else v)

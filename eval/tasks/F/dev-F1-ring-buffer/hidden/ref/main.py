import json, sys
d = json.load(sys.stdin)
cap = d["capacity"]
buf = [0] * cap
head = 0
n = 0
res = []
for op in d["ops"]:
    if op[0] == "push":
        if n == cap:
            res.append(False)
        else:
            i = head + n
            if i >= cap:
                i -= cap
            buf[i] = op[1]
            n += 1
            res.append(True)
    elif op[0] == "pop":
        if n == 0:
            res.append(None)
        else:
            res.append(buf[head])
            head += 1
            if head == cap:
                head = 0
            n -= 1
    elif op[0] == "peek":
        res.append(buf[head] if n else None)
    else:
        res.append(n)
json.dump({"results": res}, sys.stdout)

import json, sys
d = json.load(sys.stdin)
root = [s for s in d["root"].split("/") if s]
def resolve(req):
    if req == "" or "\\" in req or any(ord(c) < 32 for c in req):
        return None
    absolute = req.startswith("/")
    cur = [] if absolute else list(root)
    consumed = 0
    def inside():
        return cur[:len(root)] == root
    for seg in req.split("/"):
        if seg == "" or seg == ".":
            continue
        if seg == "..":
            if absolute and consumed < len(root):
                return None
            if not cur:
                return None
            cur.pop()
        else:
            cur.append(seg)
        consumed += 1
        if (not absolute or consumed >= len(root)) and not inside():
            return None
    if not inside():
        return None
    return "/" + "/".join(cur)
json.dump({"resolved": [resolve(r) for r in d["requests"]]}, sys.stdout)

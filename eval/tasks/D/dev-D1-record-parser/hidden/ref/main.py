import json, sys
def decode(hexs):
    if len(hexs) % 2 or any(c not in "0123456789abcdefABCDEF" for c in hexs):
        return [], {"offset": 0, "reason": "bad_hex"}
    b = bytes.fromhex(hexs)
    recs, i, acc = [], 0, 0
    while i < len(b):
        def err(r): return recs, {"offset": i, "reason": r}
        if len(b) - i < 3: return err("truncated")
        t = b[i]; n = b[i + 1] * 256 + b[i + 2]
        if t not in (1, 2, 3): return err("unknown_type")
        if (t == 1 and n % 4) or (t == 3 and n != 1): return err("bad_length")
        if len(b) - i - 3 < n: return err("truncated")
        p = b[i + 3:i + 3 + n]
        if t == 1:
            vals = [int.from_bytes(p[j:j + 4], "big") for j in range(0, n, 4)]
            recs.append({"type": 1, "count": len(vals), "sum": sum(vals)})
        elif t == 2:
            if any(c < 0x20 or c > 0x7e for c in p): return err("bad_text")
            recs.append({"type": 2, "text": p.decode("ascii")})
        else:
            recs.append({"type": 3, "ok": p[0] == acc % 256})
        acc += sum(p)
        i += 3 + n
    return recs, None
recs, e = decode(json.load(sys.stdin)["hex"])
json.dump({"records": recs, "error": e}, sys.stdout)

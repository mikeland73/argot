import sys
def parse(s):
    s = s.strip(" ")
    body = s[1:] if s.startswith("-") else s
    if not body or not all("0" <= c <= "9" for c in body):
        return None
    n = int(s)
    return n if -2**63 <= n < 2**63 else None
for line in sys.stdin:
    n = parse(line.rstrip("\n"))
    print("error: not a number" if n is None else "ok %d" % n)

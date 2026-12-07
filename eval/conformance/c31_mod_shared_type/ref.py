import sys
class Money:                       # module money
    def __init__(self, cents): self.cents = cents
    def add(self, o): return Money(self.cents + o.cents)
def parse(s):                      # module parse
    u, h = s.split(".")
    return Money(int(u) * 100 + int(h))
def fmt(m):                        # module fmt
    return "%d.%02d" % (m.cents // 100, m.cents % 100)
t = Money(0)
for line in sys.stdin:
    if line.strip():
        t = t.add(parse(line.strip()))
print(fmt(t))

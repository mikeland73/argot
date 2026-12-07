import sys
def make(step):
    state = [0]
    def nxt():
        state[0] += step
        return state[0]
    return nxt
cs = {}
for line in sys.stdin:
    p = line.split()
    if p[0] == "new":
        cs[p[1]] = make(int(p[2]))
    else:
        print(cs[p[1]]())

import sys
T = {"double": lambda x: x * 2, "inc": lambda x: x + 1, "square": lambda x: x * x}
def compose(fs):
    def run(x):
        for f in fs:
            x = f(x)
        return x
    return run
lines = sys.stdin.read().split("\n")
f = compose([T[n] for n in lines[0].split()])
print(" ".join(str(f(int(x))) for x in lines[1].split()))

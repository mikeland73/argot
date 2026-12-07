import sys
for line in sys.stdin:
    name = line.strip()
    try:
        with open(name) as f:
            xs = [int(x) for x in f.read().split()]
        print("%s lines %d sum %d" % (name, len(xs), sum(xs)))
    except FileNotFoundError:
        print("%s missing" % name)

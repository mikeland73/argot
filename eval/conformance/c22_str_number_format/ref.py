import sys
for line in sys.stdin:
    n = int(line)
    print("%6d %04x %s" % (n, n, bin(n)[2:]))

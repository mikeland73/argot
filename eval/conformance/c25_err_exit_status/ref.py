import sys
total = 0
for n, line in enumerate(sys.stdin, 1):
    s = line.strip()
    if not s.isdigit() or int(s) == 0:
        print("fatal: line %d" % n)
        sys.exit(2)
    total += int(s)
    print(total)

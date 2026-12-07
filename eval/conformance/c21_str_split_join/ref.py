import sys
for line in sys.stdin:
    f = [x.strip(" \t") for x in line.rstrip("\n").split(",")]
    print("|".join(f), len(f))

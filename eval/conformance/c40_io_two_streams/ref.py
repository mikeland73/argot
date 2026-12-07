import sys
no = ne = 0
for line in sys.stdin:
    lvl, _, msg = line.rstrip("\n").partition(" ")
    if lvl == "out":
        print(msg); no += 1
    elif lvl == "err":
        sys.stderr.write(msg + "\n"); ne += 1
print("out %d err %d" % (no, ne))

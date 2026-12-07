import sys
bal = ok = bad = 0
for line in sys.stdin:
    trial = bal
    good = True
    for x in map(int, line.split()):
        trial += x
        if trial < 0:
            good = False
            break
    if good:
        bal = trial; ok += 1; print(bal)
    else:
        bad += 1; print("rolled back")
print("final %d applied %d rejected %d" % (bal, ok, bad))

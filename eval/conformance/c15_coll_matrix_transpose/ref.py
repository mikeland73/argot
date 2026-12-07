import sys
m = [line.split() for line in sys.stdin if line.strip()]
for j in range(len(m[0])):
    print(" ".join(m[i][j] for i in range(len(m))))

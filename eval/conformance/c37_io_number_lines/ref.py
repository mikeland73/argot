import sys
data = sys.stdin.buffer.read()
lines = data.decode("utf-8").split("\n")
if lines and lines[-1] == "":
    lines.pop()
for i, l in enumerate(lines, 1):
    print("%d: %s" % (i, l))
print("lines %d bytes %d" % (len(lines), len(data)))

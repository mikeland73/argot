import sys
data = sys.stdin.buffer.read().decode("utf-8")
for line in data.split("\n")[:-1]:
    print(len(line), len(line.encode("utf-8")))

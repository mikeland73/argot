import sys
lines = sys.stdin.read().split("\n")
if lines and lines[-1] == "":
    lines.pop()
text = "".join(l.upper() + "\n" for l in reversed(lines))
with open("out.txt", "w") as f:
    f.write(text)
with open("out.txt") as f:
    back = f.read()
sys.stdout.write(back)
print("wrote %d bytes" % len(back.encode()))

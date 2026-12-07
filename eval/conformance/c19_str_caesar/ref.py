import sys
lines = sys.stdin.read().split("\n")
k = int(lines[0])
def rot(c):
    if "a" <= c <= "z": return chr((ord(c) - 97 + k) % 26 + 97)
    if "A" <= c <= "Z": return chr((ord(c) - 65 + k) % 26 + 65)
    return c
for l in lines[1:-1]:
    print("".join(rot(c) for c in l))

import sys
class Point:
    def __init__(self, x, y):
        self.x, self.y = x, y
cur = Point(0, 0)
saved = Point(0, 0)
for line in sys.stdin:
    p = line.split()
    if p[0] == "move":
        cur = Point(cur.x + int(p[1]), cur.y + int(p[2]))
    elif p[0] == "save":
        saved = Point(cur.x, cur.y)
    elif p[0] == "show":
        print(cur.x, cur.y)
    elif p[0] == "saved":
        print(saved.x, saved.y)

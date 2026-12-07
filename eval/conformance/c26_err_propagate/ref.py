import sys
class Err(Exception):
    pass
def parse(s):
    try:
        return int(s)
    except ValueError:
        raise Err("parse: bad input")
def validate(n):
    if not 1 <= n <= 100:
        raise Err("range: %d out of bounds" % n)
    return n
def compute(n):
    return 100 // n
for line in sys.stdin:
    try:
        print(compute(validate(parse(line.strip()))))
    except Err as e:
        print(e)

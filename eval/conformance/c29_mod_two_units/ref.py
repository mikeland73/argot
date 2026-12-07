import sys
class stats:                       # stands in for a separate module
    @staticmethod
    def mean_floor(xs): return sum(xs) // len(xs)
    @staticmethod
    def spread(xs): return max(xs) - min(xs)
for line in sys.stdin:
    xs = [int(x) for x in line.split()]
    print(stats.mean_floor(xs), stats.spread(xs))

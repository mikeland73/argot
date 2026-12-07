import sys
class metric:
    @staticmethod
    def describe(mm): return "%d cm %d mm" % (mm // 10, mm % 10)
class imperial:
    @staticmethod
    def describe(mm): return "%d in" % (mm // 25)
for line in sys.stdin:
    mm = int(line)
    print(metric.describe(mm), "/", imperial.describe(mm))

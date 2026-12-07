import sys
class bounded:                     # stands in for a module with private parts
    def __init__(self, cap): self.__cap, self.__xs = cap, []
    def __evict(self): self.__xs.pop(0)
    def push(self, v):
        if len(self.__xs) == self.__cap: self.__evict()
        self.__xs.append(v)
    def len(self): return len(self.__xs)
    def total(self): return sum(self.__xs)
lines = sys.stdin.read().split()
b = bounded(int(lines[0]))
for x in lines[1:]:
    b.push(int(x))
    print(b.len(), b.total())

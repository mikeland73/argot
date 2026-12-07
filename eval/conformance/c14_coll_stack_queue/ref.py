import sys
from collections import deque
st, q = [], deque()
for line in sys.stdin:
    p = line.split()
    if p[0] == "push": st.append(int(p[1]))
    elif p[0] == "enq": q.append(int(p[1]))
    elif p[0] == "pop": print(st.pop() if st else "empty")
    elif p[0] == "deq": print(q.popleft() if q else "empty")

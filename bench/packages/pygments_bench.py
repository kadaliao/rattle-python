# Highlights Python source as HTML.
import time
from pygments import highlight
from pygments.lexers import PythonLexer
from pygments.formatters import HtmlFormatter
src = '''
import os, sys
class Point:
    """A point."""
    def __init__(self, x: float, y: float = 0.0):
        self.x, self.y = x, y
    def dist(self, other) -> float:
        return ((self.x - other.x) ** 2 + (self.y - other.y) ** 2) ** 0.5
def main(argv=sys.argv):
    pts = [Point(i, i * 2) for i in range(10) if i % 2 == 0]
    print(f"{len(pts)} points, {sum(p.dist(Point(0)) for p in pts):.3f}")  # comment
    return {"a": [1, 2, 3], 'b': None, r"raw\\n": 0x1f}
''' * 20
lexer, fmt = PythonLexer(), HtmlFormatter()
start = time.perf_counter()
n = 0
for _ in range(20):
    n += len(highlight(src, lexer, fmt))
print(n)
print(f"time {time.perf_counter() - start:.3f}")

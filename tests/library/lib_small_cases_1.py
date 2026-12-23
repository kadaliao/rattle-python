import array, heapq, binascii, collections, collections.abc as abc, types, typing, codeop, warnings, asyncio
def show(n, f):
    try: print(n, f())
    except BaseException as e: print(n, type(e).__name__, e)
a = array.array("i", [1, 2])
show(2, lambda: setattr(a, "typecode", "b"))
show(3, lambda: setattr(a, "itemsize", 3))
def g():
    yield G.gi_running
G = g()
async def co(): return C.cr_running
C = co()
show(6, lambda: C.send(None))
async def ag(): yield 1
A = ag()
class Bad:
    def __init__(self, h): self.h = h
    def __lt__(self, o): self.h.clear(); return NotImplemented
h = []
h.extend(Bad(h) for _ in range(5))
show(8, lambda: heapq.heappop(h))
show(10, lambda: heapq.heappop([]))
show(12, lambda: binascii.a2b_uu(b"\x7f"))
show(13, lambda: binascii.a2b_uu(b" "))
show(14, lambda: binascii.a2b_uu(b"!\xff"))
d = collections.deque([1, 2, 3])
show(15, lambda: d.__delitem__(1))
show(16, lambda: d)
show(17, lambda: isinstance(d, abc.MutableSequence))
show(18, lambda: d.append())
show(19, lambda: d.rotate(1, 2))
show(20, lambda: [isinstance(x, abc.Buffer) for x in (b"", bytearray(), memoryview(b""), "", a)])
show(21, lambda: [isinstance(x, abc.Callable) for x in (len, show, int, "".join, 5)])
show(22, lambda: [isinstance(x, abc.Hashable) for x in (b"", bytearray(), [], {}, set(), (), show, len, a, d)])
show(23, lambda: [isinstance(x, abc.Sequence) for x in (b"", bytearray(), [], (), range(1), memoryview(b""), d, a, "")])
P = collections.namedtuple("P", "x y")
show(24, lambda: (P.__module__, P(1, 2)._asdict()))
type Al = int | str
show(25, lambda: (Al.__module__, Al.__name__, Al.__value__))
TV = typing.TypeVar("TV")
show(26, lambda: (TV.__module__, typing.NewType("N", int).__module__))
show(27, lambda: codeop.compile_command("if 1:"))
show(28, lambda: codeop.compile_command("x = ("))
show(29, lambda: codeop.compile_command("x = )"))
show(30, lambda: compile("def f():", "", "exec", 0x4000))
show(31, lambda: _IncompleteInputError.__mro__)
class Sub(collections.deque): pass
import copy, pickle
show(32, lambda: (type(copy.copy(Sub([1], 3))).__name__, copy.copy(Sub([1], 3)).maxlen, type(copy.deepcopy(Sub([1]))).__name__))
show(33, lambda: d.insert(0))
show(36, lambda: collections.deque(1))
show(37, lambda: collections.deque([1], -1))
show(38, lambda: collections.deque(maxlen=2, iterable="abc"))
show(39, lambda: warnings.warn("x", 5))
show(40, lambda: warnings.warn_explicit("m", UserWarning, "f.py", "z"))
show(41, lambda: exec(b"# -*- coding: latin-1 -*-\nx = '\xe4'\nprint(ascii(x))"))
show(44, lambda: exec(b"\xef\xbb\xbfprint(1)"))
show(45, lambda: eval(b" 1+1"))
show(46, lambda: exec("\0"))
show(47, lambda: [].index(1, 2, 3, 4))
show(48, lambda: memoryview(b"abc").hex(":"))
show(49, lambda: (1).__add__("x"))

import array, copy, sys, pickle
a = array.array('u', 'héllo')
print(a, a.tounicode(), a[1], len(a), a.itemsize)
a.fromunicode('xy')
print(a, a.tolist())
a.append('z')
print(a)
w = array.array('w', 'abc')
print(w, w == array.array('u', 'abc'), w.tobytes())
try: array.array('b').tounicode()
except ValueError as e: print(e)
print(memoryview(array.array('i', [1, 2, 3])).tolist())
import _thread, _datetime, _io, _pickle
def f(): return sys._getframe().f_back is not None
try: sys.intern(1)
except TypeError as e: print(e)

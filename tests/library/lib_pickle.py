import pickle, copy, uuid, unittest, tomllib, timeit, mimetypes, codecs, io, http.cookies
from concurrent.futures import ThreadPoolExecutor, as_completed, wait
from http import HTTPStatus
class P:
    def __init__(self, a): self.a = a; self.b = [a]
    def __eq__(self, o): return self.__dict__ == o.__dict__
class S:
    __slots__ = ("x",)
    def __init__(self): self.x = 5
class G:
    def __getstate__(self): return {"z": 1}
    def __setstate__(self, s): self.got = s
import collections, datetime, enum
class Col(enum.Enum): RED = 1
Pt = collections.namedtuple("Pt", "x y")
for proto in range(0, 6):
    for v in (None, True, 5, -3, 2**70, 1.5, "héy", b"\x00\xff", [1, [2]], (1,), (), {"a": {1, 2}}, frozenset([3]), P(3), Col.RED, Pt(1, 2), datetime.date(2020, 1, 2), collections.OrderedDict(a=1), range(3), len, P):
        d = pickle.dumps(v, proto); r = pickle.loads(d)
        if r != v: print("differs", proto, v, r)
print(pickle.dumps([1, "a", 2.5, None, (1, 2)], 2), pickle.dumps({"k": [True]}, 0), pickle.dumps(P(1), 4))
l = []; l.append(l); r = pickle.loads(pickle.dumps(l)); print(r[0] is r, pickle.loads(pickle.dumps(S())).x, pickle.loads(pickle.dumps(G())).got)
for f in (lambda: pickle.dumps(lambda: 1), lambda: pickle.loads(b""), lambda: pickle.loads(b"\x80\x04)\x81.") if 0 else pickle.loads(b"")):
    try: f()
    except Exception as e: print(type(e).__name__)
u = uuid.UUID("12345678123456781234567812345678"); print(u, repr(u), u.hex, u.version, u.int, uuid.uuid5(uuid.NAMESPACE_DNS, "python.org"), uuid.uuid3(uuid.NAMESPACE_URL, "x"), len(str(uuid.uuid4())), uuid.uuid4().version)
print(tomllib.loads('a = 1\nb = "x\\n"\n[t]\nc = [1, 2.5, true]\nd = 2020-01-02T03:04:05Z\n[[arr]]\nn = 0x1F\n[[arr]]\ns = \'\'\'multi\nline\'\'\'\n'))
try: tomllib.loads("a = ")
except tomllib.TOMLDecodeError as e: print(e)
with ThreadPoolExecutor(max_workers=2) as ex:
    fs = [ex.submit(pow, i, 2) for i in range(4)]; print([f.result() for f in fs], list(ex.map(abs, [-1, 2])), sorted(f.result() for f in as_completed(fs)), len(wait(fs).done))
    bad = ex.submit(lambda: 1 / 0); print(type(bad.exception()).__name__)
print(HTTPStatus.NOT_FOUND, HTTPStatus(200).phrase, HTTPStatus.OK == 200, repr(HTTPStatus.OK), HTTPStatus.NOT_FOUND.description, HTTPStatus.OK.is_success)
c = http.cookies.SimpleCookie(); c["a"] = "b c"; c["a"]["path"] = "/"; c["a"]["httponly"] = True; print(c.output(), http.cookies.SimpleCookie("x=1; y=\"q r\"")["y"].value)
print(mimetypes.guess_type("a.html"), mimetypes.guess_type("x.tar.gz"), mimetypes.guess_extension("image/png"), timeit.timeit("1+1", number=1) >= 0 if 0 else "")
print(codecs.encode("hello", "rot13"), codecs.decode(b"6162", "hex"), codecs.lookup("utf8").name, codecs.getincrementaldecoder("utf-8")().decode(b"\xc3"), list(codecs.iterdecode([b"\xc3", b"\xa9"], "utf-8")))
class T(unittest.TestCase):
    def setUp(self): self.v = 3
    def test_a(self): self.assertEqual(self.v, 3)
    def test_b(self):
        with self.assertRaises(ZeroDivisionError): 1 / 0
        with self.assertRaisesRegex(ValueError, "in.*lit"): int("x")
        self.assertIn(1, [1]); self.assertAlmostEqual(1.0, 1.00000001); self.assertTrue(1); self.assertIsNone(None); self.assertDictEqual({1: 2}, {1: 2})
    @unittest.skip("no")
    def test_c(self): pass
    def test_d(self): self.assertEqual([1, 2], [1, 3])
    def test_e(self):
        for i in range(2):
            with self.subTest(i=i): self.assertEqual(i, 0)
r = unittest.TextTestRunner(stream=io.StringIO()).run(unittest.defaultTestLoader.loadTestsFromTestCase(T))
print(r.testsRun, len(r.failures), len(r.errors), len(r.skipped), r.wasSuccessful(), r.failures[0][1].splitlines()[-4:])
from unittest.mock import Mock, patch, MagicMock
m = Mock(return_value=3); print(m(1, a=2), m.called, m.call_args, m.call_count); m.assert_called_once_with(1, a=2); m.x.y.return_value = 4; print(m.x.y(), MagicMock().__len__())

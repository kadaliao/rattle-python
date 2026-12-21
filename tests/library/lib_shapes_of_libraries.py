# the kind of code that libraries consist of
import abc, collections, collections.abc, contextlib, functools, inspect, itertools, operator, re, sys, threading, typing, warnings, weakref, types, enum, string, io, os, json
class Registry(collections.abc.MutableMapping):
    def __init__(self, *a, **k): self._d = {}; self.update(*a, **k)
    def __getitem__(self, k): return self._d[k.lower()]
    def __setitem__(self, k, v): self._d[k.lower()] = v
    def __delitem__(self, k): del self._d[k.lower()]
    def __iter__(self): return iter(self._d)
    def __len__(self): return len(self._d)
r = Registry(A=1); r["Bee"] = 2; print(dict(r), "BEE" in r, r.get("nope", 5), r.pop("a"), list(r.items()), r.setdefault("z", 9), len(r))
class cached:
    def __init__(self, f): self.f = f; functools.update_wrapper(self, f)
    def __get__(self, o, t=None):
        if o is None: return self
        v = o.__dict__[self.f.__name__] = self.f(o); return v
class Page:
    n = 0
    @cached
    def body(self): "The body."; Page.n += 1; return "x" * 3
p = Page(); print(p.body, p.body, Page.n, Page.body.__doc__)
class Field:
    count = itertools.count()
    def __init__(self, kind=str, default=None, required=False): self.kind, self.default, self.required, self.i = kind, default, required, next(self.count)
    def clean(self, v):
        if v is None:
            if self.required: raise ValueError("required")
            return self.default
        return self.kind(v)
class ModelMeta(type):
    def __new__(m, name, bases, ns):
        fields = {}
        for b in bases: fields.update(getattr(b, "_fields", {}))
        for k in [k for k, v in ns.items() if isinstance(v, Field)]: fields[k] = ns.pop(k)
        ns["_fields"] = dict(sorted(fields.items(), key=lambda kv: kv[1].i))
        return super().__new__(m, name, bases, ns)
class Model(metaclass=ModelMeta):
    def __init__(self, **kw):
        errors = {}
        for k, f in self._fields.items():
            try: setattr(self, k, f.clean(kw.pop(k, None)))
            except (ValueError, TypeError) as e: errors[k] = str(e)
        if kw: errors["extra"] = sorted(kw)
        if errors: raise ValueError(errors)
    def dump(self): return {k: getattr(self, k) for k in self._fields}
class User(Model):
    name = Field(required=True); age = Field(int, 0)
class Admin(User): level = Field(int, 1)
print(Admin(name="ann", age="41").dump(), list(Admin._fields))
try: User(age="x", foo=1)
except ValueError as e: print(e)
class App:
    def __init__(self): self.routes = []; self.hooks = collections.defaultdict(list)
    def route(self, rule, methods=("GET",)):
        pat = re.compile("^" + re.sub(r"<(?:(\w+):)?(\w+)>", lambda m: f"(?P<{m[2]}>" + (r"\d+" if m[1] == "int" else r"[^/]+") + ")", rule) + "$")
        def deco(f): self.routes.append((pat, methods, f)); return f
        return deco
    def before(self, f): self.hooks["before"].append(f); return f
    def __call__(self, method, path):
        for h in self.hooks["before"]:
            out = h(method, path)
            if out is not None: return out
        for pat, methods, f in self.routes:
            m = pat.match(path)
            if m and method in methods:
                sig = inspect.signature(f)
                args = {k: sig.parameters[k].annotation(v) if sig.parameters[k].annotation is not inspect.Parameter.empty else v for k, v in m.groupdict().items()}
                return f(**args)
        return "404", 404
app = App()
@app.route("/")
def index(): return "home"
@app.route("/user/<int:id>/<name>", methods=("GET", "POST"))
def user(id: int, name): return json.dumps({"id": id + 1, "name": name})
@app.before
def guard(m, path):
    if path.startswith("/secret"): return "no", 403
print(app("GET", "/"), app("POST", "/user/41/bob"), app("GET", "/user/x/y"), app("GET", "/secret/1"), app("POST", "/"))
class Template:
    TOK = re.compile(r"(\{\{.*?\}\}|\{%.*?%\})")
    def __init__(self, src): self.parts = self.TOK.split(src)
    def render(self, **ctx): return "".join(self._run(iter(self.parts), ctx))
    def _run(self, it, ctx, until=None):
        for t in it:
            if t.startswith("{{"):
                name, *filters = [x.strip() for x in t[2:-2].split("|")]
                v = functools.reduce(lambda o, k: o[k] if isinstance(o, dict) else getattr(o, k), name.split("."), ctx)
                for f in filters: v = getattr(str(v), f)()
                yield str(v)
            elif t.startswith("{%"):
                words = t[2:-2].split()
                if words[0] == until: return
                if words[0] == "for":
                    body = []; depth = 1
                    for u in it:
                        if u.startswith("{%"): depth += {"for": 1, "endfor": -1}.get(u[2:-2].split()[0], 0)
                        if not depth: break
                        body.append(u)
                    for x in ctx[words[3]]: yield from self._run(iter(body), {**ctx, words[1]: x})
            else: yield t
print(Template("<{% for u in users %}{{ u.name | upper }}:{% for t in tags %}{{t}}{% endfor %};{% endfor %}>").render(users=[{"name": "ann"}, {"name": "bo"}], tags=[1, 2]))
_local = threading.local(); _local.x = 1; print(_local.x, hasattr(_local, "y"))
class Signal:
    def __init__(self): self.subs = weakref.WeakSet()
    def connect(self, f): self.subs.add(f); return f
    def send(self, *a): return sorted(f(*a) for f in self.subs)
s = Signal()
@s.connect
def one(x): return x + 1
print(s.send(1))
class Proxy:
    __slots__ = ("_o",)
    def __init__(self, o): object.__setattr__(self, "_o", o)
    def __getattr__(self, n): return getattr(self._o, n)
    def __setattr__(self, n, v): setattr(self._o, n, v)
    def __getitem__(self, k): return self._o[k]
    __str__ = lambda self: str(self._o); __len__ = lambda self: len(self._o)
px = Proxy([3, 1, 2]); px.sort(); print(px, len(px), px[0])
class Op(enum.Enum):
    ADD = ("+", operator.add); MUL = ("*", operator.mul)
    def __init__(self, sign, f): self.sign = sign; self.f = f
    def __call__(self, a, b): return self.f(a, b)
print([(o.name, o.sign, o(3, 4)) for o in Op], Op(("+", operator.add)).name)
with warnings.catch_warnings(record=True) as w:
    warnings.simplefilter("always"); warnings.warn("old", DeprecationWarning); print(len(w), w[0].category.__name__, w[0].message)
with contextlib.redirect_stdout(io.StringIO()) as out: print("hidden")
print(repr(out.getvalue()), string.Template("$a and ${b}").substitute(a=1, b=2), f"{'x':>{4}}|{3.14159:.{2}f}|{1e6:,.0f}|{True!r}|{ {'a': 1}['a'] }")
def curry(f): return lambda *a: f(*a) if len(a) >= len(inspect.signature(f).parameters) else curry(functools.partial(f, *a))
print(curry(lambda a, b, c: a + b * c)(1)(2)(3), types.SimpleNamespace(a=1, b="c"), typing.Optional[int], list[int], int | None)
class Graph:
    def __init__(self, edges):
        self.adj = collections.defaultdict(set)
        for a, b in edges: self.adj[a].add(b); self.adj[b].add(a)
    def bfs(self, s):
        seen, q = {s}, collections.deque([s])
        while q:
            n = q.popleft(); yield n
            for m in sorted(self.adj[n] - seen): seen.add(m); q.append(m)
print(list(Graph([(1, 2), (1, 3), (2, 4), (4, 5)]).bfs(1)))
class Money(typing.NamedTuple):
    amount: int
    cur: str = "EUR"
    def __add__(self, o): return self._replace(amount=self.amount + o.amount)
print(Money(3) + Money(4), sum([Money(1), Money(2)], Money(0)), Money(3) == (3, "EUR"), {Money(1): 2}[Money(1)])
@functools.wraps(print)
def shout(*a, **k): print(*[str(x).upper() for x in a], **k)
shout("a", "b", sep="-"); print(shout.__name__, shout.__wrapped__ is print)

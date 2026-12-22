# Renders a Mako template with a loop and a function, many times.
import time
from mako.template import Template
t = Template("""<%def name="row(u)"><tr><td>${u['name'] | h}</td><td>${u['email'].lower()}</td><td>${"%.2f" % u['score']}</td></tr></%def>
<table>
% for u in users:
  % if u['active']:
${row(u)}
  % endif
% endfor
</table><p>${len(users)} users, total ${round(sum(u['score'] for u in users), 1)}</p>""")
users = [{"name": f"user <{i}>", "email": f"User{i}@Example.COM", "score": i * 1.37 % 100, "active": i % 3 != 0} for i in range(200)]
start = time.perf_counter()
n = 0
for _ in range(300):
    n += len(t.render(users=users))
print(n)
print(f"time {time.perf_counter() - start:.3f}")

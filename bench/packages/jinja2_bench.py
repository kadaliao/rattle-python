# Renders a page with a loop, filters, macros and inheritance, many times.
import time
from jinja2 import Environment, DictLoader
env = Environment(loader=DictLoader({
    "base.html": "<html><title>{% block title %}{% endblock %}</title><body>{% block body %}{% endblock %}</body></html>",
    "page.html": """{% extends "base.html" %}{% macro row(u) %}<tr class="{{ loop_class }}"><td>{{ u.name|title }}</td><td>{{ u.email|lower }}</td><td>{{ "%.2f"|format(u.score) }}</td></tr>{% endmacro %}
{% block title %}{{ title|upper }}{% endblock %}{% block body %}<table>{% for u in users if u.active %}{{ row(u) }}{% endfor %}</table>
<p>{{ users|selectattr("active")|list|length }} active, total {{ users|sum(attribute="score")|round(1) }}</p>{% endblock %}""",
}))
users = [{"name": f"user number {i}", "email": f"User{i}@Example.COM", "score": i * 1.37 % 100, "active": i % 3 != 0} for i in range(200)]
t = env.get_template("page.html")
start = time.perf_counter()
n = 0
for _ in range(300):
    n += len(t.render(title="report", users=users, loop_class="r"))
print(n)
print(f"time {time.perf_counter() - start:.3f}")

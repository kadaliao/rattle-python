# Renders a table and markup with rich into a string.
import time, io
from rich.console import Console
from rich.table import Table
start = time.perf_counter()
n = 0
for k in range(15):
    out = io.StringIO()
    c = Console(file=out, width=100, color_system="truecolor", force_terminal=True)
    t = Table(title=f"Report {k}")
    for name in ("Name", "Count", "Share"):
        t.add_column(name, justify="right" if name != "Name" else "left")
    for i in range(60):
        t.add_row(f"[bold]item {i}[/bold]", str(i * k), f"{i / 60:.1%}")
    c.print(t)
    c.print("[red]Error[/red] in [link=http://x]file[/link] :smile: " * 5)
    n += len(out.getvalue())
print(n)
print(f"time {time.perf_counter() - start:.3f}")

# Renders Markdown with markdown-it-py.
import time
from markdown_it import MarkdownIt
md = MarkdownIt("commonmark").enable("table")
text = """# Title {i}

Some *emphasis*, **strong**, `code` and a [link](http://x.y/{i}).

- item one
- item two with `code`
  1. nested
  2. list

> a quote
> over lines

| a | b |
|---|---|
| {i} | {i} |

```python
print({i})
```
"""
doc = "\n".join(text.format(i=i) for i in range(60))
start = time.perf_counter()
n = 0
for _ in range(30):
    n += len(md.render(doc))
print(n)
print(f"time {time.perf_counter() - start:.3f}")

# Parses HTML and searches it with BeautifulSoup and its pure-Python parser.
import time
from bs4 import BeautifulSoup
html = "<html><body>" + "".join(f'<div class="item c{i % 5}" id="d{i}"><a href="/p/{i}">Link {i}</a><p>Text <b>{i}</b> &amp; more</p></div>' for i in range(300)) + "</body></html>"
start = time.perf_counter()
n = 0
for _ in range(8):
    soup = BeautifulSoup(html, "html.parser")
    n += len(soup.find_all("a")) + len(soup.select("div.c3 > p b")) + len(soup.get_text())
print(n)
print(f"time {time.perf_counter() - start:.3f}")

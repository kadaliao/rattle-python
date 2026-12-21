counts = {}
for i in range(100000):
    k = (i * 7919) % 1000
    counts[k] = counts.get(k, 0) + 1
print(len(counts), counts[0], counts[999])

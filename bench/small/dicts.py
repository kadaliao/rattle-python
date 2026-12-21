# Dictionaries with int and str keys.
def count_numbers(n):
    counts = {}
    for i in range(n):
        k = i * 7919 % 10007
        counts[k] = counts.get(k, 0) + 1
    return counts

def count_words(n):
    counts = {}
    for i in range(n):
        word = f"word{i % 5003}"
        if word in counts:
            counts[word] += 1
        else:
            counts[word] = 1
    return counts

a = count_numbers(3000000)
b = count_words(1000000)
print(len(a), a[0], a[9999], len(b), b["word7"], max(b.values()))

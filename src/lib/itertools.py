from _rt import (it_chain, it_count as count_, it_cycle, it_repeat, it_accumulate, it_takewhile, it_dropwhile, it_filterfalse,
                 it_compress, it_starmap, it_slice, it_zip_longest, it_groupby, it_product, it_permutations, it_combinations,
                 it_combinations_repeated, it_pairwise, it_batched, it_tee)

def chain(*iterables):
    return it_chain(iterables)

chain.from_iterable = it_chain

def count(start=0, step=1):
    return count_(start, step)

def cycle(iterable):
    return it_cycle(iterable)

def repeat(object, times=None):
    return it_repeat(object, times)

def accumulate(iterable, func=None, *, initial=None):
    return it_accumulate(iterable, func, initial)

def takewhile(predicate, iterable):
    return it_takewhile(predicate, iterable)

def dropwhile(predicate, iterable):
    return it_dropwhile(predicate, iterable)

def filterfalse(predicate, iterable):
    return it_filterfalse(predicate, iterable)

def compress(data, selectors):
    return it_compress(data, selectors)

def starmap(function, iterable):
    return it_starmap(function, iterable)

def islice(iterable, start, *args):
    if len(args) == 0:
        return it_slice(iterable, None, start, None)
    if len(args) == 1:
        return it_slice(iterable, start, args[0], None)
    if len(args) > 2:
        raise TypeError(f"islice expected at most 4 arguments, got {len(args) + 2}")
    return it_slice(iterable, start, args[0], args[1])

def zip_longest(*iterables, fillvalue=None):
    return it_zip_longest(iterables, fillvalue)

def groupby(iterable, key=None):
    return it_groupby(iterable, key)

def product(*iterables, repeat=1):
    return it_product(iterables, repeat)

def permutations(iterable, r=None):
    return it_permutations(iterable, r)

def combinations(iterable, r):
    return it_combinations(iterable, r)

def combinations_with_replacement(iterable, r):
    return it_combinations_repeated(iterable, r)

def pairwise(iterable):
    return it_pairwise(iterable)

def batched(iterable, n, *, strict=False):
    return it_batched(iterable, n, strict)

def tee(iterable, n=2):
    return it_tee(iterable, n)

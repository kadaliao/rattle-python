from _rt import zlib_crc32, zlib_adler32, zlib_decompress, library_error_class
import heapq as _heapq

error = library_error_class("zlib.error")
MAX_WBITS = 15
DEF_BUF_SIZE = 16384
DEF_MEM_LEVEL = 8
DEFLATED = 8
ZLIB_VERSION = ZLIB_RUNTIME_VERSION = "1.3.1"
Z_NO_COMPRESSION = 0
Z_BEST_SPEED = 1
Z_BEST_COMPRESSION = 9
Z_DEFAULT_COMPRESSION = -1
Z_DEFAULT_STRATEGY = 0
Z_FILTERED = 1
Z_HUFFMAN_ONLY = 2
Z_RLE = 3
Z_FIXED = 4
Z_NO_FLUSH = 0
Z_PARTIAL_FLUSH = 1
Z_SYNC_FLUSH = 2
Z_FULL_FLUSH = 3
Z_FINISH = 4
Z_BLOCK = 5
Z_TREES = 6

def crc32(data, value=0, /):
    return zlib_crc32(data, value)

def adler32(data, value=1, /):
    return zlib_adler32(data, value)

def decompress(data, /, wbits=MAX_WBITS, bufsize=DEF_BUF_SIZE):
    if bufsize < 0:
        raise ValueError("bufsize must be non-negative")
    return zlib_decompress(data, wbits)

def compress(data, /, level=Z_DEFAULT_COMPRESSION, wbits=MAX_WBITS):
    if not -1 <= level <= 9:
        raise error("Bad compression level")
    packer = compressobj(level, DEFLATED, wbits)
    return packer.compress(data) + packer.flush()

def compressobj(level=Z_DEFAULT_COMPRESSION, method=DEFLATED, wbits=MAX_WBITS, memLevel=DEF_MEM_LEVEL,
                strategy=Z_DEFAULT_STRATEGY, zdict=None):
    return Compress(level, method, wbits, memLevel, strategy, zdict)

def decompressobj(wbits=MAX_WBITS, zdict=b""):
    return Decompress(wbits, zdict)

# The lengths and distances of matches: where each code begins, and how many more bits it has

_LENGTH_FROM = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258]
_LENGTH_MORE = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0]
_FAR_FROM = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
             8193, 12289, 16385, 24577]
_FAR_MORE = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13]
_ORDER = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15]

def _codes_of(starts: list[int], count: int) -> list[int]:
    """The code of each number below count"""
    out: list[int] = []
    code = 0
    for i in range(count):
        while code + 1 < len(starts) and starts[code + 1] <= i:
            code += 1
        out.append(code)
    return out

_length_codes: list[int] = _codes_of(_LENGTH_FROM, 259)
_near_codes: list[int] = _codes_of(_FAR_FROM, 257)

def _far_code(far: int) -> int:
    if far <= 256:
        return _near_codes[far]
    code = 16
    while code < 29 and _FAR_FROM[code + 1] <= far:
        code += 1
    return code

def _bit_lengths(counts: list[int], most: int) -> list[int]:
    """How long the Huffman code of each symbol is, and none is longer than most"""
    out = [0] * len(counts)
    used: list[int] = [i for i in range(len(counts)) if counts[i] > 0]
    if len(used) < 2:
        for i in used:
            out[i] = 1
        return out
    weights: list[int] = [counts[i] for i in used]
    while True:
        # A node is a leaf below len(used).
        parents = [0] * (2 * len(used))
        heap: list[tuple[int, int]] = [(weights[i], i) for i in range(len(used))]
        _heapq.heapify(heap)
        node = len(used)
        while len(heap) > 1:
            a = _heapq.heappop(heap)
            b = _heapq.heappop(heap)
            parents[a[1]] = node
            parents[b[1]] = node
            _heapq.heappush(heap, (a[0] + b[0], node))
            node += 1
        depths = [0] * node
        deepest = 0
        for i in range(node - 2, -1, -1):
            depths[i] = depths[parents[i]] + 1
            if depths[i] > deepest:
                deepest = depths[i]
        if deepest <= most:
            for i in range(len(used)):
                out[used[i]] = depths[i]
            return out
        # Weights that are closer to each other give a tree that is less deep.
        weights = [(w + 3) // 4 for w in weights]

def _backwards(code: int, count: int) -> int:
    out = 0
    for _ in range(count):
        out = out << 1 | code & 1
        code >>= 1
    return out

def _codes(lengths: list[int]) -> list[int]:
    """The code of each symbol, as its bits go to the stream"""
    counts = [0] * 17
    for n in lengths:
        counts[n] += 1
    counts[0] = 0
    after = [0] * 17
    code = 0
    for n in range(1, 16):
        code = code + counts[n - 1] << 1
        after[n] = code
    out = [0] * len(lengths)
    for i in range(len(lengths)):
        n = lengths[i]
        if n:
            out[i] = _backwards(after[n], n)
            after[n] += 1
    return out

_FIXED: list[int] = [8] * 144 + [9] * 112 + [7] * 24 + [8] * 8
_FIXED_FAR: list[int] = [5] * 30

def _runs(lengths: list[int]) -> list[int]:
    """Code lengths, with runs written as one symbol: each item is the symbol and 32 times what follows it"""
    out: list[int] = []
    i = 0
    while i < len(lengths):
        n = lengths[i]
        j = i + 1
        while j < len(lengths) and lengths[j] == n:
            j += 1
        run = j - i
        i = j
        if n == 0:
            while run >= 11:
                step = min(run, 138)
                out.append(18 + 32 * (step - 11))
                run -= step
            if run >= 3:
                out.append(17 + 32 * (run - 3))
                run = 0
        else:
            out.append(n)
            run -= 1
            while run >= 3:
                step = min(run, 6)
                out.append(16 + 32 * (step - 3))
                run -= step
        for _ in range(run):
            out.append(n)
    return out

_MOST = 1 << 15

class Compress:
    __module__ = "zlib"

    def __init__(self, level: int, method: int, wbits: int, memLevel: int, strategy: int, zdict):
        if method != DEFLATED or not 1 <= memLevel <= 9 or not -1 <= level <= 9 or not 0 <= strategy <= 4:
            raise ValueError("Invalid initialization option")
        if not (8 <= wbits <= 15 or 25 <= wbits <= 31 or -15 <= wbits <= -9):
            raise ValueError("Invalid initialization option")
        self._level = 6 if level < 0 else level
        self._strategy = strategy
        self._kind = 0 if wbits < 0 else 1 if wbits <= 15 else 2
        self._bits = (abs(wbits) & 15) or 15
        self._out: list[int] = []
        self._acc = 0
        self._held = 0
        self._data: list[int] = []
        # Where the part of the data begins that isn't written yet
        self._at = 0
        self._head: dict[int, int] = {}
        self._before: list[int] = []
        self._sum = 0 if self._kind == 2 else 1
        self._size = 0
        self._begun = False
        self._ended = False
        self._dict_sum = -1
        if zdict is not None:
            zdict = bytes(zdict)
            self._dict_sum = adler32(zdict)
            for b in zdict[-_MOST:]:
                self._data.append(b)
            self._at = len(self._data)

    def __reduce_ex__(self, protocol):
        raise TypeError("cannot pickle 'zlib.Compress' object")

    def copy(self):
        if self._ended:
            raise ValueError("Inconsistent stream state")
        out = Compress(self._level, DEFLATED, 15, DEF_MEM_LEVEL, self._strategy, None)
        out._kind, out._bits = self._kind, self._bits
        out._out, out._acc, out._held = self._out[:], self._acc, self._held
        out._data, out._at, out._head, out._before = self._data[:], self._at, self._head.copy(), self._before[:]
        out._sum, out._size, out._begun, out._dict_sum = self._sum, self._size, self._begun, self._dict_sum
        return out

    __copy__ = copy

    def __deepcopy__(self, memo):
        return self.copy()

    def _put(self, value: int, count: int):
        self._acc |= value << self._held
        self._held += count
        while self._held >= 8:
            self._out.append(self._acc & 255)
            self._acc >>= 8
            self._held -= 8

    def _align(self):
        if self._held:
            self._put(0, 8 - self._held)

    def _begin(self):
        self._begun = True
        if self._kind == 1:
            level = 0 if self._level < 2 else 1 if self._level < 6 else 2 if self._level == 6 else 3
            first = (self._bits - 8) << 4 | 8
            second = level << 6 | (32 if self._dict_sum >= 0 else 0)
            second += (31 - (first * 256 + second) % 31) % 31
            self._out.append(first)
            self._out.append(second)
            if self._dict_sum >= 0:
                self._big(self._dict_sum)
        elif self._kind == 2:
            for b in (31, 139, 8, 0, 0, 0, 0, 0, 2 if self._level == 9 else 4 if self._level == 1 else 0, 3):
                self._out.append(b)

    def _big(self, value: int):
        for shift in (24, 16, 8, 0):
            self._out.append(value >> shift & 255)

    def _taken(self) -> bytes:
        out = bytes(self._out)
        self._out = []
        return out

    def compress(self, data, /):
        data = memoryview(data).tobytes()
        if self._ended:
            raise error("Error -2 while compressing data: inconsistent stream state")
        if not self._begun:
            self._begin()
        if self._kind == 2:
            self._sum = crc32(data, self._sum)
        elif self._kind == 1:
            self._sum = adler32(data, self._sum)
        self._size += len(data)
        mine = self._data
        for b in data:
            mine.append(b)
        while len(self._data) - self._at >= 65536:
            self._block(self._at + 65536 - 258, False)
        return self._taken()

    def flush(self, mode=Z_FINISH, /):
        if mode == Z_NO_FLUSH:
            return b""
        if self._ended:
            raise error("Error -2 while flushing: inconsistent stream state")
        if not self._begun:
            self._begin()
        if mode == Z_FINISH:
            self._block(len(self._data), True)
            self._align()
            if self._kind == 1:
                self._big(self._sum)
            elif self._kind == 2:
                for value in (self._sum, self._size & 0xffffffff):
                    for shift in (0, 8, 16, 24):
                        self._out.append(value >> shift & 255)
            self._ended = True
            self._data = []
            return self._taken()
        if self._at < len(self._data):
            self._block(len(self._data), False)
        if mode in (Z_SYNC_FLUSH, Z_FULL_FLUSH):
            # An empty stored block
            self._put(0, 3)
            self._align()
            for b in (0, 0, 255, 255):
                self._out.append(b)
            if mode == Z_FULL_FLUSH:
                self._data, self._before, self._head, self._at = [], [], {}, 0
        elif mode == Z_PARTIAL_FLUSH:
            self._put(2, 3)
            self._put(0, 7)
        return self._taken()

    def _block(self, end: int, last: bool):
        """Writes the data up to end as a block"""
        start = self._at
        if self._level == 0:
            while True:
                stop = min(end, start + 65535)
                final = last and stop == end
                self._put(1 if final else 0, 3)
                self._align()
                size = stop - start
                for b in (size & 255, size >> 8, ~size & 255, ~size >> 8 & 255):
                    self._out.append(b)
                for i in range(start, stop):
                    self._out.append(self._data[i])
                start = stop
                if start == end:
                    break
        else:
            self._write(self._tokens(start, end), start, end, last)
        self._at = end
        # Only the last 32 KB can be in a match.
        if self._at > 4 * _MOST:
            drop = self._at - _MOST
            self._data = self._data[drop:]
            self._before = []
            self._head = {}
            self._at -= drop

    def _tokens(self, start: int, end: int) -> list[int]:
        """The bytes and the matches: a match is its length << 16 | its distance"""
        data, before, head = self._data, self._before, self._head
        out: list[int] = []
        if self._strategy == Z_HUFFMAN_ONLY:
            return data[start:end]
        tries = [0, 4, 6, 12, 16, 32, 128, 256, 1024, 4096][self._level]
        good = [0, 8, 16, 32, 16, 32, 128, 128, 258, 258][self._level]
        lazy = self._level >= 4
        window = min((1 << self._bits) - 262, _MOST) if self._bits > 8 else 250
        only_runs = self._strategy == Z_RLE
        i = start
        # The match before this place that waits for a better one
        held_length = 0
        held_far = 0
        while i < end:
            best = 0
            far = 0
            if i + 2 < len(data):
                while len(before) < i:
                    self._note(len(before))
                key = data[i] << 16 | data[i + 1] << 8 | data[i + 2]
                at = head.get(key, -1)
                left = tries
                most = min(258, end - i)
                while at >= 0 and left > 0 and i - at <= window:
                    if only_runs and at != i - 1:
                        break
                    if best == 0 or (best < most and data[at + best] == data[i + best]):
                        n = 0
                        while n < most and data[at + n] == data[i + n]:
                            n += 1
                        if n > best:
                            best = n
                            far = i - at
                            if n >= good or n == most:
                                break
                    at = before[at]
                    left -= 1
            if best < 3 or best == 3 and far > 4096:
                best = 0
            if held_length:
                if best > held_length:
                    out.append(data[i - 1])
                    held_length, held_far = best, far
                    i += 1
                    continue
                out.append(held_length << 16 | held_far)
                i += held_length - 1
                held_length = 0
                continue
            if best == 0:
                out.append(data[i])
                i += 1
            elif lazy and best < good and i + 1 < end:
                held_length, held_far = best, far
                i += 1
            else:
                out.append(best << 16 | far)
                i += best
        if held_length:
            out.append(held_length << 16 | held_far)
        return out

    def _note(self, i: int):
        """Makes the three bytes at i known to later matches"""
        data = self._data
        if i + 2 >= len(data):
            self._before.append(-1)
            return
        key = data[i] << 16 | data[i + 1] << 8 | data[i + 2]
        self._before.append(self._head.get(key, -1))
        self._head[key] = i

    def _write(self, tokens: list[int], start: int, end: int, last: bool):
        counts = [0] * 286
        fars = [0] * 30
        counts[256] = 1
        more = 0
        for t in tokens:
            if t < 256:
                counts[t] += 1
            else:
                code = _length_codes[t >> 16]
                far = _far_code(t & 65535)
                counts[257 + code] += 1
                fars[far] += 1
                more += _LENGTH_MORE[code] + _FAR_MORE[far]
        lengths = _bit_lengths(counts, 15)
        far_lengths = _bit_lengths(fars, 15)
        if max(far_lengths) == 0:
            far_lengths[0] = 1
        count = 286
        while count > 257 and lengths[count - 1] == 0:
            count -= 1
        far_count = 30
        while far_count > 1 and far_lengths[far_count - 1] == 0:
            far_count -= 1
        runs = _runs(lengths[:count] + far_lengths[:far_count])
        run_counts = [0] * 19
        for r in runs:
            run_counts[r & 31] += 1
        run_lengths = _bit_lengths(run_counts, 7)
        order = 19
        while order > 4 and run_lengths[_ORDER[order - 1]] == 0:
            order -= 1
        size = 17 + 3 * order + more
        for i in range(19):
            size += run_counts[i] * (run_lengths[i] + (2 if i == 16 else 3 if i == 17 else 7 if i == 18 else 0))
        fixed = 3 + more
        for i in range(286):
            size += counts[i] * lengths[i]
            fixed += counts[i] * _FIXED[i]
        for i in range(30):
            size += fars[i] * far_lengths[i]
            fixed += fars[i] * 5
        end_mark = 1 if last else 0
        if (end - start + 4) * 8 + 3 < min(size, fixed) and end - start <= 65535 and self._strategy != Z_FIXED:
            self._put(end_mark, 3)
            self._align()
            n = end - start
            for b in (n & 255, n >> 8, ~n & 255, ~n >> 8 & 255):
                self._out.append(b)
            for i in range(start, end):
                self._out.append(self._data[i])
            return
        if fixed <= size or self._strategy == Z_FIXED:
            self._put(end_mark | 2, 3)
            lengths, far_lengths = _FIXED, _FIXED_FAR
        else:
            self._put(end_mark | 4, 3)
            self._put(count - 257, 5)
            self._put(far_count - 1, 5)
            self._put(order - 4, 4)
            for i in range(order):
                self._put(run_lengths[_ORDER[i]], 3)
            run_codes = _codes(run_lengths)
            for r in runs:
                i = r & 31
                self._put(run_codes[i], run_lengths[i])
                if i >= 16:
                    self._put(r >> 5, 2 if i == 16 else 3 if i == 17 else 7)
        codes = _codes(lengths)
        far_codes = _codes(far_lengths)
        for t in tokens:
            if t < 256:
                self._put(codes[t], lengths[t])
            else:
                n = t >> 16
                code = _length_codes[n]
                self._put(codes[257 + code], lengths[257 + code])
                self._put(n - _LENGTH_FROM[code], _LENGTH_MORE[code])
                far = _far_code(t & 65535)
                self._put(far_codes[far], far_lengths[far])
                self._put((t & 65535) - _FAR_FROM[far], _FAR_MORE[far])
        self._put(codes[256], lengths[256])

class _Short(Exception):
    """There is not enough input yet."""

def _table(lengths: list[int]) -> dict[int, int]:
    """From 1 << length | code, the first bit first, to the symbol"""
    counts = [0] * 16
    for n in lengths:
        counts[n] += 1
    counts[0] = 0
    left = 1
    for n in range(1, 16):
        left = (left << 1) - counts[n]
        if left < 0:
            raise ValueError("over-subscribed")
    codes = [0] * 17
    code = 0
    for n in range(1, 16):
        code = code + counts[n - 1] << 1
        codes[n] = code
    out: dict[int, int] = {}
    for i in range(len(lengths)):
        n = lengths[i]
        if n:
            out[1 << n | codes[n]] = i
            codes[n] += 1
    return out

class _Inflate:
    """Takes a deflate stream apart, as far as its input goes"""

    def __init__(self, wbits: int, zdict: bytes):
        # 0 is a plain stream, 1 one of zlib, 2 one of gzip, and 3 either of the two
        self.kind = 0 if wbits < 0 else 1 if wbits <= 15 else 2 if wbits <= 31 else 3
        self.bits = abs(wbits) & 15
        self.zdict = zdict
        self.data = b""
        self.at = 0
        self.acc = 0
        self.held = 0
        # What was given out, or 32 KB of it, and what is still to give
        self.out: list[int] = []
        self.given = 0
        # head, block, stored, codes, sum, end
        self.state = "head"
        self.last = False
        self.left = 0
        self.table: dict[int, int] = {}
        self.fars: dict[int, int] = {}
        self.sum = 1
        self.size = 0
        if self.kind == 0:
            self.state = "block"
            for b in zdict[-_MOST:]:
                self.out.append(b)
            self.given = len(self.out)

    def copy(self):
        out = _Inflate(15, b"")
        out.kind, out.bits, out.zdict, out.data, out.at = self.kind, self.bits, self.zdict, self.data, self.at
        out.acc, out.held, out.out, out.given, out.state = self.acc, self.held, self.out[:], self.given, self.state
        out.last, out.left, out.table, out.fars = self.last, self.left, self.table, self.fars
        out.sum, out.size = self.sum, self.size
        return out

    def take(self, count: int) -> int:
        while self.held < count:
            if self.at >= len(self.data):
                raise _Short
            self.acc |= self.data[self.at] << self.held
            self.at += 1
            self.held += 8
        out = self.acc & (1 << count) - 1
        self.acc >>= count
        self.held -= count
        return out

    def symbol(self, table: dict[int, int], what: str) -> int:
        code = 1
        for _ in range(15):
            code = code << 1 | self.take(1)
            found = table.get(code, -1)
            if found >= 0:
                return found
        raise error(f"Error -3 while decompressing data: invalid {what} code")

    def run(self, data: bytes, most: int) -> bytes:
        """Gives out no more than most bytes, or all that there are if it is 0"""
        if data:
            self.data = self.data[self.at:] + data
            self.at = 0
        while self.state != "end" and (most == 0 or len(self.out) - self.given < most):
            # Where to go back to if the input ends in the middle
            saved = (self.at, self.acc, self.held)
            try:
                self.step(most)
            except _Short:
                # codes() goes back to its last symbol by itself.
                if self.state != "codes":
                    self.at, self.acc, self.held = saved
                break
        stop = len(self.out) if most == 0 else min(len(self.out), self.given + most)
        out = bytes(self.out[self.given:stop])
        self.given = stop
        if self.given > 4 * _MOST:
            self.out = self.out[self.given - _MOST:]
            self.given = _MOST
        return out

    def step(self, most: int):
        state = self.state
        if state == "codes":
            self.codes(most)
        elif state == "stored":
            if self.left == 0:
                self.state = "sum" if self.last else "block"
                return
            if self.at >= len(self.data):
                raise _Short
            n = min(self.left, len(self.data) - self.at)
            for b in self.data[self.at:self.at + n]:
                self.out.append(b)
            self.at += n
            self.left -= n
        elif state == "block":
            self.block()
        elif state == "head":
            self.head()
        else:
            self.check()

    def head(self):
        first = self.take(8)
        second = self.take(8)
        if self.kind >= 2 and first == 31 and second == 139:
            self.kind = 2
            if self.take(8) != 8:
                raise error("Error -3 while decompressing data: unknown compression method")
            flags = self.take(8)
            self.take(32)
            self.take(16)
            if flags & 4:
                for _ in range(self.take(16)):
                    self.take(8)
            for bit in (8, 16):
                if flags & bit:
                    while self.take(8):
                        pass
            if flags & 2:
                self.take(16)
            self.sum = 0
        else:
            if self.kind == 2 or (first * 256 + second) % 31:
                raise error("Error -3 while decompressing data: incorrect header check")
            self.kind = 1
            if first & 15 != 8:
                raise error("Error -3 while decompressing data: unknown compression method")
            if (first >> 4) + 8 > (self.bits or 15):
                raise error("Error -3 while decompressing data: invalid window size")
            if second & 32:
                want = 0
                for _ in range(4):
                    want = want << 8 | self.take(8)
                if not self.zdict:
                    raise error("Error 2 while decompressing data")
                if adler32(self.zdict) != want:
                    raise error("Error -3 while setting zdict: incorrect data")
                for b in self.zdict[-_MOST:]:
                    self.out.append(b)
                self.given = len(self.out)
        self.state = "block"

    def block(self):
        self.last = self.take(1) == 1
        kind = self.take(2)
        if kind == 0:
            self.take(self.held & 7)
            size = self.take(16)
            if self.take(16) != size ^ 65535:
                raise error("Error -3 while decompressing data: invalid stored block lengths")
            self.left = size
            self.state = "stored"
            return
        if kind == 1:
            self.table = _table(_FIXED)
            self.fars = _table([5] * 32)
        elif kind == 2:
            count = self.take(5) + 257
            far_count = self.take(5) + 1
            order = self.take(4) + 4
            if count > 286 or far_count > 30:
                raise error("Error -3 while decompressing data: too many length or distance symbols")
            lengths = [0] * 19
            for i in range(order):
                lengths[_ORDER[i]] = self.take(3)
            try:
                table = _table(lengths)
            except ValueError:
                raise error("Error -3 while decompressing data: invalid code lengths set") from None
            all_lengths: list[int] = []
            while len(all_lengths) < count + far_count:
                n = self.symbol(table, "code lengths")
                if n < 16:
                    all_lengths.append(n)
                    continue
                value = 0
                if n == 16:
                    if not all_lengths:
                        raise error("Error -3 while decompressing data: invalid bit length repeat")
                    value = all_lengths[-1]
                    times = self.take(2) + 3
                elif n == 17:
                    times = self.take(3) + 3
                else:
                    times = self.take(7) + 11
                for _ in range(times):
                    all_lengths.append(value)
            if len(all_lengths) > count + far_count:
                raise error("Error -3 while decompressing data: invalid bit length repeat")
            try:
                self.table = _table(all_lengths[:count])
                self.fars = _table(all_lengths[count:])
            except ValueError:
                raise error("Error -3 while decompressing data: invalid literal/lengths set") from None
        else:
            raise error("Error -3 while decompressing data: invalid block type")
        self.state = "codes"

    def codes(self, most: int):
        out = self.out
        while most == 0 or len(out) - self.given < most:
            saved = (self.at, self.acc, self.held)
            try:
                n = self.symbol(self.table, "literal/length")
                if n < 256:
                    out.append(n)
                    continue
                if n == 256:
                    self.state = "sum" if self.last else "block"
                    return
                if n > 285:
                    raise error("Error -3 while decompressing data: invalid literal/length code")
                length = _LENGTH_FROM[n - 257] + self.take(_LENGTH_MORE[n - 257])
                far = self.symbol(self.fars, "distance")
                if far > 29:
                    raise error("Error -3 while decompressing data: invalid distance code")
                far = _FAR_FROM[far] + self.take(_FAR_MORE[far])
            except _Short:
                self.at, self.acc, self.held = saved
                raise
            start = len(out) - far
            if start < 0:
                raise error("Error -3 while decompressing data: invalid distance too far back")
            for i in range(start, start + length):
                out.append(out[i])

    def note(self, given: bytes):
        """The sum of what was given out"""
        if self.kind == 1:
            self.sum = adler32(given, self.sum)
        elif self.kind == 2:
            self.sum = crc32(given, self.sum)
        self.size += len(given)

    def check(self):
        self.take(self.held & 7)
        rest = bytes(self.out[self.given:])
        if self.kind == 1:
            want = 0
            for _ in range(4):
                want = want << 8 | self.take(8)
            if want != adler32(rest, self.sum):
                raise error("Error -3 while decompressing data: incorrect data check")
        elif self.kind == 2:
            want = self.take(32)
            size = self.take(32)
            if want != crc32(rest, self.sum):
                raise error("Error -3 while decompressing data: incorrect data check")
            if size != (self.size + len(rest)) & 0xffffffff:
                raise error("Error -3 while decompressing data: incorrect length check")
        # Whole bytes that were read too early
        self.at -= self.held // 8
        self.acc = self.held = 0
        self.state = "end"

class Decompress:
    __module__ = "zlib"

    def __init__(self, wbits: int, zdict):
        if not (wbits == 0 or 8 <= wbits <= 15 or 24 <= wbits <= 31 or 40 <= wbits <= 47 or -15 <= wbits <= -8):
            raise ValueError("Invalid initialization option")
        try:
            zdict = memoryview(zdict).tobytes()
        except TypeError:
            raise TypeError("zdict argument must support the buffer protocol") from None
        self._stream = _Inflate(wbits, zdict)
        self.unused_data = b""
        self.unconsumed_tail = b""
        self.eof = False

    def __reduce_ex__(self, protocol):
        raise TypeError("cannot pickle 'zlib.Decompress' object")

    def copy(self):
        out = Decompress(15, b"")
        out._stream = self._stream.copy()
        out.unused_data, out.unconsumed_tail, out.eof = self.unused_data, self.unconsumed_tail, self.eof
        return out

    __copy__ = copy

    def __deepcopy__(self, memo):
        return self.copy()

    def decompress(self, data, /, max_length=0):
        data = memoryview(data).tobytes()
        if max_length < 0:
            raise ValueError("max_length must be non-negative")
        if self.eof:
            self.unused_data += data
            return b""
        stream = self._stream
        out = stream.run(data, max_length)
        stream.note(out)
        self._after(max_length > 0 and len(out) == max_length)
        return out

    def _after(self, full: bool):
        stream = self._stream
        self.unconsumed_tail = b""
        if stream.state == "end" and stream.given == len(stream.out):
            self.eof = True
            self.unused_data += stream.data[stream.at:]
            stream.data = b""
            stream.at = 0
        elif full:
            # The caller gives this back.
            self.unconsumed_tail = stream.data[stream.at:]
            stream.data = b""
            stream.at = 0

    def flush(self, length=DEF_BUF_SIZE, /):
        if length <= 0:
            raise ValueError("length must be greater than zero")
        if self.eof:
            return b""
        out = self._stream.run(self.unconsumed_tail, 0)
        self._stream.note(out)
        self._after(False)
        return out

class _ZlibDecompressor:
    __module__ = "zlib"

    def __init__(self, wbits=MAX_WBITS, zdict=b""):
        self._stream = _Inflate(wbits, bytes(zdict))
        self.unused_data = b""
        self.eof = False
        self.needs_input = True

    def __reduce_ex__(self, protocol):
        raise TypeError("cannot pickle 'zlib._ZlibDecompressor' object")

    def decompress(self, data, max_length=-1):
        data = memoryview(data).tobytes()
        if self.eof:
            raise EOFError("End of stream already reached")
        stream = self._stream
        if max_length == 0:
            stream.data = stream.data[stream.at:] + data
            stream.at = 0
            self.needs_input = False
            return b""
        out = stream.run(data, max(max_length, 0))
        stream.note(out)
        if stream.state == "end" and stream.given == len(stream.out):
            self.eof = True
            self.needs_input = False
            self.unused_data = stream.data[stream.at:]
        else:
            self.needs_input = stream.given == len(stream.out) and (max_length < 0 or len(out) < max_length)
        return out

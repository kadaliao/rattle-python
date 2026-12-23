# What the module lzma is made of: the coder of LZMA and LZMA2, and the formats .xz and .lzma around it.
from zlib import crc32

FORMAT_AUTO, FORMAT_XZ, FORMAT_ALONE, FORMAT_RAW = 0, 1, 2, 3
CHECK_NONE, CHECK_CRC32, CHECK_CRC64, CHECK_SHA256, CHECK_ID_MAX, CHECK_UNKNOWN = 0, 1, 4, 10, 15, 16
FILTER_LZMA1 = 0x4000000000000001
FILTER_LZMA2, FILTER_DELTA, FILTER_X86, FILTER_POWERPC, FILTER_IA64, FILTER_ARM, FILTER_ARMTHUMB, FILTER_SPARC = 0x21, 3, 4, 5, 6, 7, 8, 9
_BRANCHES = (FILTER_X86, FILTER_POWERPC, FILTER_IA64, FILTER_ARM, FILTER_ARMTHUMB, FILTER_SPARC)
MF_HC3, MF_HC4, MF_BT2, MF_BT3, MF_BT4 = 3, 4, 0x12, 0x13, 0x14
MODE_FAST, MODE_NORMAL = 1, 2
PRESET_DEFAULT, PRESET_EXTREME = 6, 0x80000000

class LZMAError(Exception):
    """Call to the underlying liblzma library failed."""
    __module__ = "_lzma"

_XZ_MAGIC = b"\xfd7zXZ\x00"

# Where the probabilities of each kind begin in the list of all
_IS_MATCH, _IS_REP, _IS_REP0, _IS_REP1, _IS_REP2, _IS_LONG = 0, 192, 204, 216, 228, 240
_SLOTS, _SPECIAL, _ALIGN, _LENGTHS, _REP_LENGTHS, _LITERALS = 432, 688, 804, 820, 1334, 1848
_TOP = 1 << 24

def _corrupt():
    return LZMAError("Corrupt input data")

def _unsupported():
    return LZMAError("Invalid or unsupported options")

# CRC64, in two halves so that no number needs more than 63 bits
def _crc64_table():
    low, high = [], []
    for i in range(256):
        lo, hi = i, 0
        for _ in range(8):
            odd = lo & 1
            lo = lo >> 1 | (hi & 1) << 31
            hi >>= 1
            if odd:
                lo ^= 0xD7870F42
                hi ^= 0xC96C5795
        low.append(lo)
        high.append(hi)
    return low, high

_crc64_tables = []

class _Check:
    def __init__(self, kind):
        self.kind = kind
        self.crc = 0
        self.lo = self.hi = 0xFFFFFFFF
        self.hash = None
        if kind == CHECK_SHA256:
            from hashlib import sha256
            self.hash = sha256()

    def size(self):
        return (0, 4, 4, 4, 8, 8, 8, 16, 16, 16, 32, 32, 32, 64, 64, 64)[self.kind]

    def update(self, data):
        if self.kind == CHECK_CRC32:
            self.crc = crc32(data, self.crc)
        elif self.kind == CHECK_CRC64:
            if not _crc64_tables:
                _crc64_tables.append(_crc64_table())
            low, high = _crc64_tables[0]
            lo, hi = self.lo, self.hi
            for b in data:
                i = (lo ^ b) & 255
                lo = (lo >> 8 | (hi & 255) << 24) ^ low[i]
                hi = hi >> 8 ^ high[i]
            self.lo, self.hi = lo, hi
        elif self.hash is not None:
            self.hash.update(data)

    def digest(self):
        if self.kind == CHECK_CRC32:
            return self.crc.to_bytes(4, "little")
        if self.kind == CHECK_CRC64:
            return (self.lo ^ 0xFFFFFFFF).to_bytes(4, "little") + (self.hi ^ 0xFFFFFFFF).to_bytes(4, "little")
        if self.hash is not None:
            return self.hash.digest()
        return b""

def is_check_supported(check, /):
    """Test whether the given integrity check is supported."""
    return check in (CHECK_NONE, CHECK_CRC32, CHECK_CRC64, CHECK_SHA256)

# What both directions keep between the symbols
class _State:
    def __init__(self):
        self.lc, self.lp, self.pb = 3, 0, 2
        self.probs = [1024]
        self.state = 0
        self.rep0 = self.rep1 = self.rep2 = self.rep3 = 0

    def reset(self, lc, lp, pb):
        self.lc, self.lp, self.pb = lc, lp, pb
        self.reset_state()

    def reset_state(self):
        self.probs = [1024] * (_LITERALS + (0x300 << (self.lc + self.lp)))
        self.state = 0
        self.rep0 = self.rep1 = self.rep2 = self.rep3 = 0

    def props(self):
        return (self.pb * 5 + self.lp) * 9 + self.lc

def _split_props(b):
    if b > 224:
        raise _unsupported()
    lc, b = b % 9, b // 9
    return lc, b % 5, b // 5

class _Decoder:
    def __init__(self):
        self.s = _State()
        self.data = b""         # what is decoded, and where
        self.at = 0
        self.range = self.code = 0
        self.out = bytearray()  # what came out, as far back as distances go
        self.cut = 0            # how much of it is gone
        self.start = 0          # where the dictionary begins, counted from the very beginning
        self.dict_size = 1 << 23

    def total(self):
        return self.cut + len(self.out)

    # Drops what no distance reaches and nobody waits for any more.
    def trim(self, given):
        size = max(self.dict_size, 4096)
        gone = min(given - self.cut, len(self.out) - size)
        if gone > size + 65536:
            del self.out[:gone]
            self.cut += gone

    def begin(self, data, at):
        if data[at] != 0:
            raise _corrupt()
        self.data = data
        self.range = 0xFFFFFFFF
        self.code = int.from_bytes(data[at + 1:at + 5], "big")
        self.at = at + 5

    def bit(self, i):
        if self.range < _TOP:
            self.range <<= 8
            self.code = self.code << 8 | self.data[self.at]
            self.at += 1
        p = self.s.probs[i]
        bound = (self.range >> 11) * p
        if self.code < bound:
            self.range = bound
            self.s.probs[i] = p + (2048 - p >> 5)
            return 0
        self.range -= bound
        self.code -= bound
        self.s.probs[i] = p - (p >> 5)
        return 1

    def direct(self, n):
        out = 0
        for _ in range(n):
            if self.range < _TOP:
                self.range <<= 8
                self.code = self.code << 8 | self.data[self.at]
                self.at += 1
            self.range >>= 1
            if self.code >= self.range:
                self.code -= self.range
                out = out << 1 | 1
            else:
                out <<= 1
        return out

    def tree(self, base, n):
        m = 1
        for _ in range(n):
            m = m << 1 | self.bit(base + m)
        return m - (1 << n)

    def reverse_tree(self, base, n):
        m, out = 1, 0
        for i in range(n):
            b = self.bit(base + m)
            m = m << 1 | b
            out |= b << i
        return out

    def length(self, base, pos_state):
        if not self.bit(base):
            return 2 + self.tree(base + 2 + (pos_state << 3), 3)
        if not self.bit(base + 1):
            return 10 + self.tree(base + 130 + (pos_state << 3), 3)
        return 18 + self.tree(base + 258, 8)

    # Goes on until there are `limit` bytes. Gives True at the mark for the end.
    def run(self, limit):
        s, out = self.s, self.out
        lc, lp_mask, pb_mask = s.lc, (1 << s.lp) - 1, (1 << s.pb) - 1
        n = self.cut + len(out)
        while n < limit:
            pos = n - self.start
            pos_state = pos & pb_mask
            state = s.state
            if not self.bit(_IS_MATCH + (state << 4) + pos_state):
                before = out[-1] if pos else 0
                base = _LITERALS + 0x300 * (((pos & lp_mask) << lc) + (before >> (8 - lc)))
                m = 1
                if state >= 7:
                    if s.rep0 >= pos:
                        raise _corrupt()
                    match = out[len(out) - s.rep0 - 1]
                    while m < 256:
                        match <<= 1
                        want = match & 256
                        b = self.bit(base + 256 + want + m)
                        m = m << 1 | b
                        if want != b << 8:
                            break
                while m < 256:
                    m = m << 1 | self.bit(base + m)
                out.append(m & 255)
                n += 1
                s.state = 0 if state < 4 else state - 3 if state < 10 else state - 6
                continue
            if self.bit(_IS_REP + state):
                if not self.bit(_IS_REP0 + state):
                    if not self.bit(_IS_LONG + (state << 4) + pos_state):
                        if s.rep0 >= pos:
                            raise _corrupt()
                        out.append(out[len(out) - s.rep0 - 1])
                        n += 1
                        s.state = 9 if state < 7 else 11
                        continue
                elif not self.bit(_IS_REP1 + state):
                    s.rep0, s.rep1 = s.rep1, s.rep0
                elif not self.bit(_IS_REP2 + state):
                    s.rep0, s.rep1, s.rep2 = s.rep2, s.rep0, s.rep1
                else:
                    s.rep0, s.rep1, s.rep2, s.rep3 = s.rep3, s.rep0, s.rep1, s.rep2
                size = self.length(_REP_LENGTHS, pos_state)
                s.state = 8 if state < 7 else 11
            else:
                s.rep1, s.rep2, s.rep3 = s.rep0, s.rep1, s.rep2
                size = self.length(_LENGTHS, pos_state)
                slot = self.tree(_SLOTS + (min(size - 2, 3) << 6), 6)
                if slot < 4:
                    far = slot
                else:
                    few = (slot >> 1) - 1
                    far = (2 | slot & 1) << few
                    if slot < 14:
                        far += self.reverse_tree(_SPECIAL + far - slot, few)
                    else:
                        far += self.direct(few - 4) << 4
                        far += self.reverse_tree(_ALIGN, 4)
                        if far == 0xFFFFFFFF:
                            return True
                s.rep0 = far
                s.state = 7 if state < 7 else 10
            far = s.rep0 + 1
            if far > pos or far > self.dict_size and far > 4096:
                raise _corrupt()
            at = len(out) - far
            if far >= size:
                out += out[at:at + size]
            else:
                piece = bytes(out[at:])
                out += (piece * (size // far + 1))[:size]
            n += size
        return False

# How deep the search for an earlier copy goes, and which length is good enough, for each preset
_EFFORT = [(2, 32), (4, 48), (6, 64), (8, 96), (12, 128), (16, 192), (24, 273), (32, 273), (48, 273), (64, 273)]

class _Encoder:
    def __init__(self, lc, lp, pb, dict_size, preset):
        self.s = _State()
        self.s.reset(lc, lp, pb)
        self.data = bytearray()
        self.at = 0             # what comes next
        self.gone = 0           # how much was dropped in front
        self.dict_size = dict_size
        self.last = {}          # where three bytes were seen last
        self.chain = []         # and where before that, for each place
        self.hashed = 0
        self.depth, self.good = _EFFORT[preset]
        self.begin()

    def begin(self):
        self.low = 0
        self.range = 0xFFFFFFFF
        self.cache = 0
        self.waiting = 1
        self.out = bytearray()

    def shift(self):
        if self.low < 0xFF000000 or self.low > 0xFFFFFFFF:
            carry = self.low >> 32
            b = self.cache
            while self.waiting:
                self.out.append(b + carry & 255)
                b = 255
                self.waiting -= 1
            self.cache = self.low >> 24 & 255
        self.waiting += 1
        self.low = (self.low & 0xFFFFFF) << 8

    def finish(self):
        for _ in range(5):
            self.shift()
        return bytes(self.out)

    def bit(self, i, b):
        p = self.s.probs[i]
        bound = (self.range >> 11) * p
        if b:
            self.low += bound
            self.range -= bound
            self.s.probs[i] = p - (p >> 5)
        else:
            self.range = bound
            self.s.probs[i] = p + (2048 - p >> 5)
        while self.range < _TOP:
            self.range <<= 8
            self.shift()

    def direct(self, x, n):
        for i in range(n - 1, -1, -1):
            self.range >>= 1
            if x >> i & 1:
                self.low += self.range
            while self.range < _TOP:
                self.range <<= 8
                self.shift()

    def tree(self, base, n, x):
        m = 1
        for i in range(n - 1, -1, -1):
            b = x >> i & 1
            self.bit(base + m, b)
            m = m << 1 | b

    def reverse_tree(self, base, n, x):
        m = 1
        for i in range(n):
            b = x >> i & 1
            self.bit(base + m, b)
            m = m << 1 | b

    def length(self, base, pos_state, size):
        if size < 10:
            self.bit(base, 0)
            self.tree(base + 2 + (pos_state << 3), 3, size - 2)
        elif size < 18:
            self.bit(base, 1)
            self.bit(base + 1, 0)
            self.tree(base + 130 + (pos_state << 3), 3, size - 10)
        else:
            self.bit(base, 1)
            self.bit(base + 1, 1)
            self.tree(base + 258, 8, size - 18)

    # How many bytes are the same as those `far` before, up to `most`
    def same(self, far, most):
        data, at = self.data, self.at
        n = 0
        while n < most and data[at + n] == data[at + n - far]:
            n += 1
        return n

    def note(self, end):
        data = self.data
        while self.hashed < end:
            i = self.hashed
            if i + 2 < len(data):
                key = data[i] | data[i + 1] << 8 | data[i + 2] << 16
                self.chain.append(self.last.get(key, -1))
                self.last[key] = i + self.gone
            else:
                self.chain.append(-1)
            self.hashed += 1

    # The longest earlier copy of what comes next: its length and how far back it is
    def search(self, most):
        data, at = self.data, self.at
        best = far = 0
        if most < 3:
            return 0, 0
        key = data[at] | data[at + 1] << 8 | data[at + 2] << 16
        place = self.last.get(key, -1)
        for _ in range(self.depth):
            there = place - self.gone
            if there < 0 or at - there > self.dict_size:
                break
            if best == 0 or data[there + best] == data[at + best]:
                n = self.same(at - there, most)
                if n > best:
                    best, far = n, at - there
                    if n >= self.good or n == most:
                        break
            place = self.chain[there]
        return best, far

    # Codes everything up to `end`, or until about `room` bytes came out.
    def run(self, end, room):
        s, data = self.s, self.data
        lp_mask, pb_mask = (1 << s.lp) - 1, (1 << s.pb) - 1
        while self.at < end and len(self.out) + self.waiting < room:
            at, state = self.at, s.state
            pos = at + self.gone
            pos_state = pos & pb_mask
            most = min(end - at, 273)
            size, which = 0, -1
            for i, rep in enumerate((s.rep0, s.rep1, s.rep2, s.rep3)):
                if rep < pos and rep < at:
                    n = self.same(rep + 1, most)
                    if n > size:
                        size, which = n, i
            if size < self.good:
                n, far = self.search(most)
                if n >= 3 and n > size + 1 and (n > 3 or far < 4096):
                    size, which = n, 4
                    rep = far - 1
            if size < 2:
                self.bit(_IS_MATCH + (state << 4) + pos_state, 0)
                before = data[at - 1] if pos else 0
                base = _LITERALS + 0x300 * (((pos & lp_mask) << s.lc) + (before >> (8 - s.lc)))
                b, m = data[at], 1
                if state >= 7:
                    match = data[at - s.rep0 - 1]
                    while m < 256:
                        match <<= 1
                        want = match & 256
                        x = b >> 7 & 1
                        self.bit(base + 256 + want + m, x)
                        m = m << 1 | x
                        b <<= 1
                        if want != x << 8:
                            break
                while m < 256:
                    x = b >> 7 & 1
                    self.bit(base + m, x)
                    m = m << 1 | x
                    b <<= 1
                s.state = 0 if state < 4 else state - 3 if state < 10 else state - 6
                size = 1
            else:
                self.bit(_IS_MATCH + (state << 4) + pos_state, 1)
                if which < 4:
                    self.bit(_IS_REP + state, 1)
                    if which == 0:
                        self.bit(_IS_REP0 + state, 0)
                        self.bit(_IS_LONG + (state << 4) + pos_state, 1)
                    else:
                        self.bit(_IS_REP0 + state, 1)
                        if which == 1:
                            self.bit(_IS_REP1 + state, 0)
                            s.rep0, s.rep1 = s.rep1, s.rep0
                        else:
                            self.bit(_IS_REP1 + state, 1)
                            self.bit(_IS_REP2 + state, which - 2)
                            if which == 2:
                                s.rep0, s.rep1, s.rep2 = s.rep2, s.rep0, s.rep1
                            else:
                                s.rep0, s.rep1, s.rep2, s.rep3 = s.rep3, s.rep0, s.rep1, s.rep2
                    self.length(_REP_LENGTHS, pos_state, size)
                    s.state = 8 if state < 7 else 11
                else:
                    self.bit(_IS_REP + state, 0)
                    self.length(_LENGTHS, pos_state, size)
                    self.distance(rep, size)
                    s.rep0, s.rep1, s.rep2, s.rep3 = rep, s.rep0, s.rep1, s.rep2
                    s.state = 7 if state < 7 else 10
            self.note(at + size)
            self.at = at + size

    def distance(self, far, size):
        slot = far
        if far >= 4:
            top = far.bit_length() - 1
            slot = top << 1 | far >> (top - 1) & 1
        self.tree(_SLOTS + (min(size - 2, 3) << 6), 6, slot)
        if slot >= 4:
            few = (slot >> 1) - 1
            base = (2 | slot & 1) << few
            if slot < 14:
                self.reverse_tree(_SPECIAL + base - slot, few, far - base)
            else:
                self.direct(far - base >> 4, few - 4)
                self.reverse_tree(_ALIGN, 4, far - base & 15)

    # The mark for the end
    def mark(self):
        s = self.s
        pos_state = self.at + self.gone & (1 << s.pb) - 1
        self.bit(_IS_MATCH + (s.state << 4) + pos_state, 1)
        self.bit(_IS_REP + s.state, 0)
        self.length(_LENGTHS, pos_state, 2)
        self.distance(0xFFFFFFFF, 2)

    # Drops what no distance reaches any more.
    def trim(self):
        spare = self.at - self.dict_size
        if spare > self.dict_size + 65536:
            del self.data[:spare]
            del self.chain[:spare]
            self.gone += spare
            self.at -= spare
            self.hashed -= spare

def _number(data, at):
    out = shift = 0
    while True:
        b = data[at]
        at += 1
        out |= (b & 127) << shift
        if b < 128:
            if b == 0 and shift:
                raise _corrupt()
            return out, at
        shift += 7
        if shift > 56:
            raise _corrupt()

def _number_bytes(n):
    out = bytearray()
    while n >= 128:
        out.append(n & 127 | 128)
        n >>= 7
    out.append(n)
    return bytes(out)

_DICT_SIZES = [1 << 18, 1 << 20, 1 << 21, 1 << 22, 1 << 22, 1 << 23, 1 << 23, 1 << 24, 1 << 25, 1 << 26]

def _want_int(x):
    if not hasattr(type(x), "__index__"):
        raise TypeError(f"'{type(x).__name__}' object cannot be interpreted as an integer")

def _want_unsigned(x):
    _want_int(x)
    if x < 0:
        raise OverflowError("can't convert negative value to unsigned int")
    if x > 0xFFFFFFFF:
        raise OverflowError("Value too large for uint32_t type")

# The options of an LZMA filter: lc, lp, pb, the size of the dictionary and the preset
def _lzma_options(spec):
    for key in spec:
        if key not in ("id", "preset", "dict_size", "lc", "lp", "pb", "mode", "nice_len", "mf", "depth"):
            raise ValueError("Invalid filter specifier for LZMA filter")
    preset = spec.get("preset", PRESET_DEFAULT)
    _want_unsigned(preset)
    if preset & 31 > 9 or preset & ~(31 | PRESET_EXTREME):
        raise LZMAError(f"Invalid compression preset: {preset}")
    preset &= 31
    values = []
    for key, value in (("dict_size", _DICT_SIZES[preset]), ("lc", 3), ("lp", 0), ("pb", 2), ("mode", 2), ("nice_len", 64), ("mf", 0x14), ("depth", 0)):
        value = spec.get(key, value)
        _want_unsigned(value)
        values.append(value)
    size, lc, lp, pb, mode, nice, mf, depth = values
    if not 4096 <= size <= (1 << 30) + (1 << 29) or lc + lp > 4 or pb > 4 or mode not in (1, 2) or not 2 <= nice <= 273 or mf not in (3, 4, 0x12, 0x13, 0x14):
        raise _unsupported()
    return lc, lp, pb, size, preset

def _delta_distance(spec):
    for key in spec:
        if key not in ("id", "dist"):
            raise ValueError("Invalid filter specifier for delta filter")
    dist = spec.get("dist", 1)
    _want_unsigned(dist)
    if not 1 <= dist <= 256:
        raise _unsupported()
    return dist

def _branch_start(spec):
    for key in spec:
        if key not in ("id", "start_offset"):
            raise ValueError("Invalid filter specifier for BCJ filter")
    start = spec.get("start_offset", 0)
    _want_unsigned(start)
    if start % (1, 4, 16, 4, 2, 4)[spec["id"] - FILTER_X86]:
        raise _unsupported()
    return start

# A chain of filters: the kind and the number of each but the last, and what the last one, which has to be LZMA, says
def _chain_of(filters, last):
    if not hasattr(type(filters), "__len__") or not hasattr(type(filters), "__getitem__"):
        raise TypeError(f"object of type '{type(filters).__name__}' has no len()")
    if len(filters) > 4:
        raise ValueError("Too many filters - liblzma supports a maximum of 4")
    if len(filters) == 0:
        raise _unsupported()
    others, final = [], None
    for i in range(len(filters)):
        spec = filters[i]
        if not hasattr(type(spec), "keys"):
            raise TypeError("Filter specifier must be a dict or dict-like object")
        if "id" not in spec:
            raise ValueError("Filter specifier must have an \"id\" entry")
        which = spec["id"]
        if which == FILTER_DELTA:
            others.append((which, _delta_distance(spec)))
        elif which in _BRANCHES:
            others.append((which, _branch_start(spec)))
        elif which in (FILTER_LZMA1, FILTER_LZMA2):
            options = _lzma_options(spec)
            if i + 1 < len(filters) or which not in last:
                raise _unsupported()
            final = (which, options)
        else:
            raise ValueError(f"Invalid filter ID: {which}")
    if final is None:
        raise _unsupported()
    return others, final

# Each byte as how much it differs from the one some way before
class _Delta:
    def __init__(self, dist, encodes):
        self.encodes = encodes
        self.dist = dist
        self.old = bytearray(dist)
        self.at = 0

    def work(self, data, last):
        out, old, at, dist = bytearray(), self.old, self.at, self.dist
        for b in data:
            x = (b - old[at] if self.encodes else b + old[at]) & 255
            old[at] = b if self.encodes else x
            out.append(x)
            at += 1
            if at == dist:
                at = 0
        self.at = at
        return bytes(out)

_IA64_SLOTS = (0,) * 16 + (4, 4, 6, 6, 0, 0, 7, 7, 4, 4, 0, 0, 4, 4, 0, 0)

# The targets of jumps in machine code, counted from the beginning rather than from the jump
class _Branch:
    def __init__(self, which, start, encodes):
        self.which = which
        self.sign = 1 if encodes else -1
        self.pos = start
        self.held = b""
        self.mask = 0           # these two are for x86
        self.before = start - 5

    def work(self, data, last):
        buf = bytearray(self.held + data)
        done = self.x86(buf) if self.which == FILTER_X86 else self.fixed(buf)
        self.pos = self.pos + done & 0xFFFFFFFF
        if last:
            done = len(buf)
        self.held = bytes(buf[done:])
        return bytes(buf[:done])

    def x86(self, buf):
        i, mask = 0, self.mask
        self.before = max(self.before, self.pos - 5)
        while i + 5 <= len(buf):
            if buf[i] & 0xFE != 0xE8:
                i += 1
                continue
            far = self.pos + i - self.before
            self.before = self.pos + i
            mask = 0 if far > 5 else self.shifted(mask, far)
            top = buf[i + 4]
            if top not in (0, 255) or mask >> 1 not in (0, 1, 2, 4):
                i += 1
                mask |= 0x11 if top in (0, 255) else 1
                continue
            x = int.from_bytes(buf[i + 1:i + 5], "little")
            while True:
                y = x + self.sign * (self.pos + i + 5) & 0xFFFFFFFF
                if mask == 0:
                    break
                shift = 24 - 8 * (0, 1, 2, 2, 3)[mask >> 1]
                if y >> shift & 255 not in (0, 255):
                    break
                x = y ^ (1 << shift + 8) - 1
            buf[i + 1:i + 4] = (y & 0xFFFFFF).to_bytes(3, "little")
            buf[i + 4] = 255 if y >> 24 & 1 else 0
            i += 5
            mask = 0
        self.mask = mask
        return i

    def shifted(self, mask, far):
        for _ in range(far):
            mask = (mask & 0x77) << 1
        return mask

    # The kinds of machine whose commands all have the same size
    def fixed(self, buf):
        which = self.which
        step = 16 if which == FILTER_IA64 else 2 if which == FILTER_ARMTHUMB else 4
        i = 0
        while i + max(step, 4) <= len(buf):
            at = self.sign * (self.pos + i)
            if which == FILTER_ARM:
                if buf[i + 3] == 0xEB:
                    x = int.from_bytes(buf[i:i + 3], "little") << 2
                    buf[i:i + 3] = (x + at + self.sign * 8 >> 2 & 0xFFFFFF).to_bytes(3, "little")
            elif which == FILTER_ARMTHUMB:
                if buf[i + 1] & 0xF8 == 0xF0 and buf[i + 3] & 0xF8 == 0xF8:
                    x = (buf[i + 1] & 7) << 19 | buf[i] << 11 | (buf[i + 3] & 7) << 8 | buf[i + 2]
                    y = (x << 1) + at + self.sign * 4 >> 1
                    buf[i:i + 4] = bytes([y >> 11 & 255, 0xF0 | y >> 19 & 7, y & 255, 0xF8 | y >> 8 & 7])
                    i += 2
            elif which == FILTER_POWERPC:
                if buf[i] >> 2 == 0x12 and buf[i + 3] & 3 == 1:
                    x = int.from_bytes(buf[i:i + 4], "big") & 0x3FFFFFC
                    buf[i:i + 4] = (0x48000001 | x + at & 0x3FFFFFC).to_bytes(4, "big")
            elif which == FILTER_SPARC:
                if buf[i] == 0x40 and buf[i + 1] < 0x40 or buf[i] == 0x7F and buf[i + 1] >= 0xC0:
                    y = (int.from_bytes(buf[i:i + 4], "big") << 2) + at >> 2
                    buf[i:i + 4] = (0x40000000 | (0x3FC00000 if y >> 22 & 1 else 0) | y & 0x3FFFFF).to_bytes(4, "big")
            else:
                slots = _IA64_SLOTS[buf[i] & 31]
                for slot in range(3):
                    if slots >> slot & 1:
                        bit = 5 + 41 * slot
                        place, bit = i + (bit >> 3), bit & 7
                        whole = int.from_bytes(buf[place:place + 6], "little")
                        x = whole >> bit
                        if x >> 37 & 15 == 5 and x >> 9 & 7 == 0:
                            y = (x >> 13 & 0xFFFFF | (x >> 36 & 1) << 20) << 4
                            y = y + at >> 4
                            x = x & ~(0x8FFFFF << 13) | (y & 0xFFFFF) << 13 | (y & 0x100000) << 16
                            whole = whole & (1 << bit) - 1 | x << bit
                            buf[place:place + 6] = whole.to_bytes(6, "little")
            i += step
        return min(i, len(buf))

def _made_filters(kinds, encodes):
    return [_Delta(x, encodes) if which == FILTER_DELTA else _Branch(which, x, encodes) for which, x in kinds]

def _size_code(size):
    for i in range(40):
        if (2 | i & 1) << i // 2 + 11 >= size:
            return i
    return 40

def _size_of_code(b):
    if b > 40:
        raise _unsupported()
    return 0xFFFFFFFF if b == 40 else (2 | b & 1) << b // 2 + 11

def _encode_filter_properties(filter, /):
    """Return a bytes object encoding the options (properties) of the filter specified by *filter*."""
    if not hasattr(type(filter), "keys"):
        raise TypeError("Filter specifier must be a dict or dict-like object")
    if "id" not in filter:
        raise ValueError("Filter specifier must have an \"id\" entry")
    if filter["id"] == FILTER_DELTA:
        return bytes([_delta_distance(filter) - 1])
    if filter["id"] in _BRANCHES:
        start = _branch_start(filter)
        return start.to_bytes(4, "little") if start else b""
    if filter["id"] not in (FILTER_LZMA1, FILTER_LZMA2):
        raise ValueError(f"Invalid filter ID: {filter['id']}")
    lc, lp, pb, size, _ = _lzma_options(filter)
    if filter["id"] == FILTER_LZMA2:
        return bytes([_size_code(size)])
    return bytes([(pb * 5 + lp) * 9 + lc]) + size.to_bytes(4, "little")

def _decode_filter_properties(filter_id, encoded_props, /):
    """Return a dictionary describing the filter with ID *filter_id*."""
    data = bytes(encoded_props)
    if filter_id == FILTER_DELTA and len(data) == 1:
        return {"id": FILTER_DELTA, "dist": data[0] + 1}
    if filter_id in _BRANCHES and len(data) in (0, 4):
        return {"id": filter_id, "start_offset": int.from_bytes(data, "little")} if any(data) else {"id": filter_id}
    if filter_id == FILTER_LZMA2 and len(data) == 1:
        return {"id": FILTER_LZMA2, "dict_size": _size_of_code(data[0])}
    if filter_id == FILTER_LZMA1 and len(data) == 5:
        lc, lp, pb = _split_props(data[0])
        return {"id": FILTER_LZMA1, "dict_size": int.from_bytes(data[1:], "little"), "lc": lc, "lp": lp, "pb": pb}
    raise _unsupported()

# Where a decompressor is
_HEAD, _BLOCK, _CHUNK, _CHECKED, _FOOT, _ALONE_HEAD, _STREAM, _END = range(8)

class LZMADecompressor:
    """Create a decompressor object for decompressing data incrementally."""

    def __init__(self, format=FORMAT_AUTO, memlimit=None, filters=None):
        _want_int(format)
        if memlimit is not None:
            _want_int(memlimit)
        if memlimit is not None and format == FORMAT_RAW:
            raise ValueError("Cannot specify memory limit with FORMAT_RAW")
        if format == FORMAT_RAW and filters is None:
            raise ValueError("Must specify filters for FORMAT_RAW")
        if format != FORMAT_RAW and filters is not None:
            raise ValueError("Cannot specify filters except with FORMAT_RAW")
        if format not in (FORMAT_AUTO, FORMAT_XZ, FORMAT_ALONE, FORMAT_RAW):
            raise ValueError(f"Invalid container format: {format}")
        self.check = CHECK_UNKNOWN if format in (FORMAT_AUTO, FORMAT_XZ) else CHECK_NONE
        self.eof = False
        self.needs_input = True
        self.unused_data = b""
        self._format = format
        self._limit = memlimit
        self._data = b""
        self._d = _Decoder()
        self._given = 0         # how much of what came out was given away
        self._ready = b""       # what was filtered, but not given away yet
        self._filters = []
        self._left = -1         # how much of a stream without chunks is still to come
        self._blocks = []
        self._where = _HEAD if format == FORMAT_XZ else _ALONE_HEAD
        self._sum = _Check(CHECK_NONE)
        self._read = self._from = 0
        self._sizes = (-1, -1)
        self._fresh = True
        if format == FORMAT_RAW:
            others, (which, (lc, lp, pb, size, _)) = _chain_of(filters, (FILTER_LZMA1, FILTER_LZMA2))
            self._filters = _made_filters(reversed(others), False)
            self._d.dict_size = size
            self._where = _CHUNK
            if which == FILTER_LZMA1:
                self._d.s.reset(lc, lp, pb)
                self._where = _STREAM

    def _allow(self, size):
        if self._limit is not None and size + 100000 > self._limit:
            raise LZMAError("Memory usage limit exceeded")
        self._d.dict_size = size

    def decompress(self, data, max_length=-1):
        """Decompress *data*, returning uncompressed data as bytes."""
        _want_int(max_length)
        if self.eof:
            raise EOFError("Already at end of stream")
        self._data += bytes(memoryview(data))
        hungry = False
        while not self.eof and (max_length < 0 or len(self._ready) < max_length):
            if not self._step(max_length):
                hungry = True
                break
        out = self._ready
        if 0 <= max_length < len(out):
            out = out[:max_length]
        self._ready = self._ready[len(out):]
        if self.eof and self._ready:
            # The end is told only with the last of what comes out.
            self.eof = False
            self._where = _END
        if self.eof:
            self.unused_data = self._data
            self._data = b""
        self.needs_input = hungry and not self.eof and not self._ready
        return out

    def __reduce__(self):
        raise TypeError(f"cannot pickle '{type(self).__qualname__}' object")

    # Moves what was decoded to where it can be given away.
    def _pass(self, last=False):
        d = self._d
        new = bytes(d.out[self._given - d.cut:])
        self._given = d.total()
        for f in self._filters:
            new = f.work(new, last)
        self._sum.update(new)
        self._ready += new
        d.trim(self._given)

    def _drop(self, n):
        self._read += n
        self._data = self._data[n:]

    # Takes the next part of the data. Gives False if more has to come first.
    def _step(self, most):
        data, where = self._data, self._where
        if where == _END:
            self.eof = True
            return True
        if not data:
            return False
        if where == _ALONE_HEAD:
            if self._format == FORMAT_AUTO and data[0] == 0xFD:
                self._where = _HEAD
                return True
            return self._alone_head(data)
        if where == _HEAD:
            if data[:6] != _XZ_MAGIC[:len(data)]:
                raise LZMAError("Input format not supported by decoder")
            if len(data) < 12:
                return False
            if crc32(data[6:8]) != int.from_bytes(data[8:12], "little"):
                raise _corrupt()
            if data[6] or data[7] > 15:
                raise _unsupported()
            self.check = data[7]
            self._drop(12)
            self._where = _BLOCK
            return True
        if where == _BLOCK:
            return self._index(data) if data[0] == 0 else self._block_head(data)
        if where == _CHUNK:
            return self._chunk(data)
        if where == _CHECKED:
            # The block ends at a multiple of four.
            pad = -self._read % 4
            size = self._sum.size()
            if len(data) < pad + size:
                return False
            if any(data[:pad]) or is_check_supported(self.check) and data[pad:pad + size] != self._sum.digest():
                raise _corrupt()
            packed, plain = self._read - self._from, self._given - self._begun
            if self._sizes[0] not in (-1, packed - self._head) or self._sizes[1] not in (-1, plain):
                raise _corrupt()
            self._blocks.append((packed + size, plain))
            self._drop(pad + size)
            self._where = _BLOCK
            return True
        if where == _FOOT:
            if len(data) < 12:
                return False
            if data[10:12] != b"YZ" or crc32(data[4:10]) != int.from_bytes(data[:4], "little"):
                raise _corrupt()
            if data[8] or data[9] != self.check or (int.from_bytes(data[4:8], "little") + 1) * 4 != self._index_size:
                raise _corrupt()
            self._drop(12)
            self.eof = True
            return True
        return self._stream(data, most)

    def _block_head(self, data):
        size = (data[0] + 1) * 4
        if len(data) < size:
            return False
        if crc32(data[:size - 4]) != int.from_bytes(data[size - 4:size], "little"):
            raise _corrupt()
        flags, at = data[1], 2
        if flags & 0x3C:
            raise _unsupported()
        packed = plain = -1
        head = data[:size - 4]
        try:
            if flags & 0x40:
                packed, at = _number(head, at)
            if flags & 0x80:
                plain, at = _number(head, at)
            others = []
            for i in range((flags & 3) + 1):
                which, at = _number(head, at)
                n, at = _number(head, at)
                props = head[at:at + n]
                at += n
                if which == FILTER_DELTA and i < flags & 3 and n == 1:
                    others.append((which, props[0] + 1))
                elif which in _BRANCHES and i < flags & 3 and n in (0, 4):
                    others.append((which, int.from_bytes(props, "little")))
                elif which == FILTER_LZMA2 and i == flags & 3 and n == 1:
                    self._allow(_size_of_code(props[0]))
                else:
                    raise _unsupported()
        except IndexError:
            raise _corrupt() from None
        if any(head[at:]):
            raise _unsupported()
        self._filters = _made_filters(reversed(others), False)
        self._sum = _Check(self.check)
        self._from, self._head, self._begun = self._read, size, self._given
        self._sizes = (packed, plain)
        self._fresh = True
        self._drop(size)
        self._where = _CHUNK
        return True

    def _chunk(self, data):
        d, control = self._d, data[0]
        if control == 0:
            self._drop(1)
            self._pass(True)
            self._where = _CHECKED
            if self._format == FORMAT_RAW:
                self.eof = True
            return True
        if len(data) < 6:
            if control >= 128 or len(data) < 3:
                return False
        if control >= 0xE0 or control == 1:
            d.start = d.total()
            self._fresh = False
        elif self._fresh:
            raise _corrupt()
        size = (data[1] << 8 | data[2]) + 1
        if control < 128:
            if control > 2:
                raise _corrupt()
            if len(data) < size + 3:
                return False
            d.out += data[3:size + 3]
            self._drop(size + 3)
            self._pass()
            return True
        size += (control & 31) << 16
        packed = (data[3] << 8 | data[4]) + 1
        head = 6 if control >= 0xC0 else 5
        if len(data) < head + packed:
            return False
        if control >= 0xC0:
            lc, lp, pb = _split_props(data[5])
            if lc + lp > 4:
                raise _corrupt()
            d.s.reset(lc, lp, pb)
            self._known = True
        elif control >= 0xA0:
            d.s.reset_state()
        end = d.total() + size
        try:
            d.begin(data[head:head + packed], 0)
            marked = d.run(end)
        except IndexError:
            raise _corrupt() from None
        if marked or d.total() != end or d.code != 0 and d.at < packed:
            raise _corrupt()
        self._drop(head + packed)
        self._pass()
        return True

    def _index(self, data):
        try:
            count, at = _number(data, 1)
            if count != len(self._blocks):
                raise _corrupt()
            for i in range(count):
                packed, at = _number(data, at)
                plain, at = _number(data, at)
                if (packed, plain) != self._blocks[i]:
                    raise _corrupt()
        except IndexError:
            return False
        end = at + (-at % 4)
        if len(data) < end + 4:
            return False
        if any(data[at:end]) or crc32(data[:end]) != int.from_bytes(data[end:end + 4], "little"):
            raise _corrupt()
        self._index_size = end + 4
        self._drop(end + 4)
        self._where = _FOOT
        return True

    def _alone_head(self, data):
        size = int.from_bytes(data[1:5], "little")
        top = size.bit_length() - 1
        good = data[0] <= 224
        if good and len(data) >= 5:
            # The size of the dictionary is a power of two, or one and a half of it.
            lc, lp, pb = _split_props(data[0])
            good = lc + lp <= 4 and (size == 0xFFFFFFFF or size == 1 << max(top, 0) or size == 3 << max(top - 1, 0))
        if good and len(data) >= 13 and data[5:13] != b"\xff" * 8:
            self._left = int.from_bytes(data[5:12], "little")
            good = data[12] == 0 and self._left < 1 << 38
        if not good:
            raise LZMAError("Input format not supported by decoder")
        if len(data) < 13:
            return False
        self.check = CHECK_NONE
        self._allow(size)
        self._d.s.reset(lc, lp, pb)
        self._drop(13)
        self._where = _STREAM
        return True

    # LZMA without chunks, which doesn't say where a symbol ends: near the end of the data it's tried on a copy.
    def _stream(self, data, most):
        d = self._d
        if self._fresh:
            if len(data) < 5:
                return False
            d.begin(data, 0)
            d.start = d.total()
            self._fresh = False
        else:
            d.data = data
            d.at = 0
        end = d.total() + 65536
        if self._left >= 0:
            end = min(end, d.start + self._left)
        if len(data) - d.at > 64:
            # Every symbol takes less than 20 bytes.
            d.data = data
            marked = False
            while not marked and d.total() < end and len(data) - d.at > 64:
                marked = d.run(min(end, d.total() + 1))
        else:
            s = d.s
            kept = (s.probs[:], s.state, s.rep0, s.rep1, s.rep2, s.rep3, d.range, d.code, d.at, len(d.out))
            try:
                marked = d.run(end)
                if not marked and d.total() - d.start == self._left and d.range < _TOP:
                    d.at += 1
            except IndexError:
                s.probs, s.state, s.rep0, s.rep1, s.rep2, s.rep3, d.range, d.code, d.at, n = kept
                del d.out[n:]
                self._drop(d.at)
                return False
        done = marked or d.total() - d.start == self._left
        self._drop(d.at)
        self._pass(done)
        if done:
            if marked and d.range < _TOP:
                self._drop(1)
            self.eof = True
        return True

class LZMACompressor:
    """LZMACompressor(format=FORMAT_XZ, check=-1, preset=None, filters=None)

Create a compressor object for compressing data incrementally."""

    def __init__(self, format=FORMAT_XZ, check=-1, preset=None, filters=None):
        _want_int(format)
        _want_int(check)
        if preset is not None and filters is not None:
            raise ValueError("Cannot specify both preset and filter chain")
        if format != FORMAT_XZ and check not in (-1, CHECK_NONE):
            raise ValueError("Integrity checks are only supported by FORMAT_XZ")
        if format not in (FORMAT_XZ, FORMAT_ALONE, FORMAT_RAW):
            raise ValueError(f"Invalid container format: {format}")
        if format == FORMAT_RAW and filters is None:
            raise ValueError("Must specify filters for FORMAT_RAW")
        if check == -1:
            check = CHECK_CRC64
        if format == FORMAT_XZ and not is_check_supported(check):
            raise LZMAError("Unsupported integrity check")
        plain = FILTER_LZMA1 if format == FORMAT_ALONE else FILTER_LZMA2
        if filters is None:
            filters = [{"id": plain, "preset": PRESET_DEFAULT if preset is None else preset}]
        others, (self._kind, (lc, lp, pb, size, level)) = _chain_of(filters, (FILTER_LZMA1, FILTER_LZMA2) if format == FORMAT_RAW else (plain,))
        if format == FORMAT_ALONE and others:
            raise _unsupported()
        self._filters = _made_filters(others, True)
        self._e = _Encoder(lc, lp, pb, size, level)
        self._format = format
        self._flushed = False
        self._first = True
        self._clean = False
        self._sum = _Check(check if format == FORMAT_XZ else CHECK_NONE)
        self._plain = self._packed = 0
        self._head = b""
        if format == FORMAT_XZ:
            flags = bytes([0, check])
            self._flags = flags
            self._head = _XZ_MAGIC + flags + crc32(flags).to_bytes(4, "little")
            block = bytes([len(others)])
            for which, x in others:
                props = bytes([x - 1]) if which == FILTER_DELTA else x.to_bytes(4, "little") if x else b""
                block += bytes([which, len(props)]) + props
            block += bytes([FILTER_LZMA2, 1, _size_code(size)])
            block += bytes((-1 - len(block)) % 4)
            block = bytes([(len(block) + 1) // 4]) + block
            self._block = block + crc32(block).to_bytes(4, "little")
        elif format == FORMAT_ALONE:
            self._head = bytes([self._e.s.props()]) + size.to_bytes(4, "little") + b"\xff" * 8

    def compress(self, data, /):
        """Provide data to the compressor object."""
        if self._flushed:
            raise ValueError("Compressor has been flushed")
        data = bytes(memoryview(data))
        out, self._head = self._head, b""
        if data and self._format == FORMAT_XZ and self._plain == 0:
            out += self._block
        self._plain += len(data)
        self._sum.update(data)
        for f in self._filters:
            data = f.work(data, False)
        self._e.data += data
        return out + self._code(False)

    def __reduce__(self):
        raise TypeError(f"cannot pickle '{type(self).__qualname__}' object")

    def _code(self, last):
        e = self._e
        out = bytearray()
        if self._kind == FILTER_LZMA1:
            e.run(len(e.data) if last else len(e.data) - 273, 1 << 60)
            out += e.out
            e.out = bytearray()
            e.trim()
            return bytes(out)
        while e.at < len(e.data) and (last or len(e.data) - e.at >= 1 << 16):
            begin = e.at
            end = min(begin + (1 << 16), len(e.data))
            if self._clean:
                e.s.reset_state()
            e.begin()
            e.run(end, 1 << 60)
            packed = e.finish()
            size = end - begin - 1
            if len(packed) < end - begin:
                control = 0xE0 if self._first else 0xC0 if self._bare else 0xA0 if self._clean else 0x80
                out += bytes([control | size >> 16, size >> 8 & 255, size & 255, len(packed) - 1 >> 8, len(packed) - 1 & 255])
                if control >= 0xC0:
                    out.append(e.s.props())
                out += packed
                self._clean = self._bare = False
            else:
                out += bytes([1 if self._first else 2, size >> 8, size & 255])
                out += e.data[begin:end]
                self._bare = self._first or self._bare
                self._clean = True
            self._first = False
            e.trim()
        self._packed += len(out)
        return bytes(out)

    _bare = False

    def flush(self):
        """Finish the compression process."""
        if self._flushed:
            raise ValueError("Repeated call to flush()")
        self._flushed = True
        out, self._head = self._head, b""
        data = b""
        for f in self._filters:
            data = f.work(data, True)
        self._e.data += data
        out += self._code(True)
        if self._kind == FILTER_LZMA1:
            self._e.mark()
            return out + self._e.finish()
        if self._format == FORMAT_RAW:
            return out + b"\0"
        index = b"\0\0"
        if self._plain:
            packed = len(self._block) + self._packed + 1
            check = self._sum.digest()
            out += b"\0" + bytes(-packed % 4) + check
            index = b"\0\1" + _number_bytes(packed + len(check)) + _number_bytes(self._plain)
        index += bytes(-len(index) % 4)
        index += crc32(index).to_bytes(4, "little")
        foot = (len(index) // 4 - 1).to_bytes(4, "little") + self._flags
        return out + index + crc32(foot).to_bytes(4, "little") + foot + b"YZ"

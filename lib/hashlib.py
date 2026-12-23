from _rt import hash_digest_size, hash_block_size, hash_start, hash_update, hash_digest

algorithms_guaranteed = {"md5", "sha1", "sha224", "sha256", "sha384", "sha512", "sha3_224", "sha3_256", "sha3_384",
                         "sha3_512", "shake_128", "shake_256", "blake2b", "blake2s"}
algorithms_available = set(algorithms_guaranteed)

class HASH:
    def __init__(self, name, state):
        self.name = name
        self._state = state

    @property
    def digest_size(self):
        return hash_digest_size(self.name)

    @property
    def block_size(self):
        return hash_block_size(self.name)

    def update(self, data, /):
        hash_update(self.name, self._state, data)

    def digest(self):
        return hash_digest(self.name, self._state)

    def hexdigest(self):
        return hash_digest(self.name, self._state).hex()

    def copy(self):
        return HASH(self.name, self._state[:])

    def __repr__(self):
        return f"<{self.name} _hashlib.HASH object @ 0x{id(self):x}>"

def new(name, data=b"", *, usedforsecurity=True, **kwargs):
    if not isinstance(name, str):
        raise TypeError(f"name must be a string, not {type(name).__name__}")
    name = name.lower()
    if name in _MADE:
        return _MADE[name](data, **kwargs)
    name = name.replace("-", "")
    return HASH(name, hash_start(name, data))

def md5(data=b"", *, usedforsecurity=True):
    return HASH("md5", hash_start("md5", data))

def sha1(data=b"", *, usedforsecurity=True):
    return HASH("sha1", hash_start("sha1", data))

def sha224(data=b"", *, usedforsecurity=True):
    return HASH("sha224", hash_start("sha224", data))

def sha256(data=b"", *, usedforsecurity=True):
    return HASH("sha256", hash_start("sha256", data))

def sha384(data=b"", *, usedforsecurity=True):
    return HASH("sha384", hash_start("sha384", data))

def sha512(data=b"", *, usedforsecurity=True):
    return HASH("sha512", hash_start("sha512", data))

def file_digest(fileobj, digest, /):
    if not (hasattr(fileobj, "readinto") and hasattr(fileobj, "readable") and fileobj.readable()
            and "b" in getattr(fileobj, "mode", "b")):
        raise ValueError(f"'{fileobj!r}' is not a file-like object in binary reading mode.")
    out = new(digest) if isinstance(digest, str) else digest()
    while True:
        data = fileobj.read(262144)
        if not data:
            return out
        out.update(data)

def pbkdf2_hmac(hash_name, password, salt, iterations, dklen=None):
    import hmac
    if iterations < 1:
        raise ValueError("iteration value must be great than 0.")
    base = hmac.new(password, None, hash_name)
    if dklen is None:
        dklen = base.digest_size
    if dklen < 1:
        raise ValueError("key length must be greater than 0.")
    out = b""
    block = 1
    while len(out) < dklen:
        h = base.copy()
        h.update(salt + block.to_bytes(4, "big"))
        u = h.digest()
        total = int.from_bytes(u, "big")
        for _ in range(iterations - 1):
            h = base.copy()
            h.update(u)
            u = h.digest()
            total ^= int.from_bytes(u, "big")
        out += total.to_bytes(base.digest_size, "big")
        block += 1
    return out[:dklen]


def _bytes_of(data):
    if isinstance(data, str):
        raise TypeError("Strings must be encoded before hashing")
    return bytes(data)

# SHA-3 and SHAKE: Keccak-f[1600] on 25 words of 64 bits

_MASK = 0xFFFFFFFFFFFFFFFF
_ROUNDS = (
    0x0000000000000001, 0x0000000000008082, 0x800000000000808A, 0x8000000080008000, 0x000000000000808B,
    0x0000000080000001, 0x8000000080008081, 0x8000000000008009, 0x000000000000008A, 0x0000000000000088,
    0x0000000080008009, 0x000000008000000A, 0x000000008000808B, 0x800000000000008B, 0x8000000000008089,
    0x8000000000008003, 0x8000000000008002, 0x8000000000000080, 0x000000000000800A, 0x800000008000000A,
    0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008,
)
# For each lane in turn: where it goes and how far it turns
_MOVES = []
for _x in range(5):
    for _y in range(5):
        _MOVES.append((_x + 5 * _y, _y + 5 * ((2 * _x + 3 * _y) % 5)))
_TURNS = (0, 1, 62, 28, 27, 36, 44, 6, 55, 20, 3, 10, 43, 25, 39, 41, 45, 15, 21, 8, 18, 2, 61, 56, 14)

def _keccak(a):
    for rc in _ROUNDS:
        c = [a[x] ^ a[x + 5] ^ a[x + 10] ^ a[x + 15] ^ a[x + 20] for x in range(5)]
        for x in range(5):
            d = c[(x + 4) % 5] ^ (((c[(x + 1) % 5] << 1) | (c[(x + 1) % 5] >> 63)) & _MASK)
            for y in range(0, 25, 5):
                a[x + y] ^= d
        b = [0] * 25
        for i, j in _MOVES:
            n = _TURNS[i]
            w = a[i]
            b[j] = ((w << n) | (w >> (64 - n))) & _MASK if n else w
        for y in range(0, 25, 5):
            row = b[y:y + 5]
            for x in range(5):
                a[x + y] = row[x] ^ (~row[(x + 1) % 5] & row[(x + 2) % 5])
        a[0] ^= rc

class _Sponge:
    def __init__(self, name, rate, size, pad, data):
        self.name = name
        self._rate = rate
        self._size = size
        self._pad = pad
        self._lanes = [0] * 25
        self._rest = b""
        self.update(data)

    @property
    def digest_size(self):
        return self._size

    @property
    def block_size(self):
        return self._rate

    def update(self, data, /):
        data = self._rest + _bytes_of(data)
        rate = self._rate
        whole = len(data) - len(data) % rate
        lanes = self._lanes
        for at in range(0, whole, rate):
            for i in range(rate // 8):
                lanes[i] ^= int.from_bytes(data[at + 8 * i:at + 8 * i + 8], "little")
            _keccak(lanes)
        self._rest = data[whole:]

    @property
    def _capacity_bits(self):
        return 1600 - 8 * self._rate

    @property
    def _rate_bits(self):
        return 8 * self._rate

    @property
    def _suffix(self):
        return bytes([self._pad])

    def _squeeze(self, n):
        if n < 0:
            raise ValueError("value must be positive")
        if n >= 1 << 29:
            raise ValueError("digest length is too large")
        rate = self._rate
        block = bytearray(self._rest)
        block.append(self._pad)
        block.extend(bytes(rate - len(block)))
        block[-1] |= 0x80
        lanes = self._lanes[:]
        for i in range(rate // 8):
            lanes[i] ^= int.from_bytes(block[8 * i:8 * i + 8], "little")
        out = bytearray()
        while True:
            _keccak(lanes)
            for i in range(rate // 8):
                out += lanes[i].to_bytes(8, "little")
            if len(out) >= n:
                return bytes(out[:n])

    def digest(self):
        return self._squeeze(self._size)

    def hexdigest(self):
        return self.digest().hex()

    def copy(self):
        made = _Sponge.__new__(type(self))
        made.name, made._rate, made._size, made._pad = self.name, self._rate, self._size, self._pad
        made._lanes = self._lanes[:]
        made._rest = self._rest
        return made

    def __repr__(self):
        return f"<{self.name} _sha3.{self.name} object @ 0x{id(self):x}>"

class _Shake(_Sponge):
    @property
    def digest_size(self):
        return 0

    def digest(self, length):
        return self._squeeze(length)

    def hexdigest(self, length):
        return self._squeeze(length).hex()

def sha3_224(data=b"", *, usedforsecurity=True):
    return _Sponge("sha3_224", 144, 28, 6, data)

def sha3_256(data=b"", *, usedforsecurity=True):
    return _Sponge("sha3_256", 136, 32, 6, data)

def sha3_384(data=b"", *, usedforsecurity=True):
    return _Sponge("sha3_384", 104, 48, 6, data)

def sha3_512(data=b"", *, usedforsecurity=True):
    return _Sponge("sha3_512", 72, 64, 6, data)

def shake_128(data=b"", *, usedforsecurity=True):
    return _Shake("shake_128", 168, 0, 31, data)

def shake_256(data=b"", *, usedforsecurity=True):
    return _Shake("shake_256", 136, 0, 31, data)

# BLAKE2b (words of 64 bits) and BLAKE2s (words of 32 bits)

_SIGMA = (
    (0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15), (14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3),
    (11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4), (7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8),
    (9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13), (2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9),
    (12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11), (13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10),
    (6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5), (10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0),
)
_IV_B = (0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
         0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179)
_IV_S = (0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19)

class _Blake2:
    # bits, rounds, the turns of G, the starting words, the largest digest, key, salt and person
    _B = (64, 12, (32, 24, 16, 63), _IV_B, 64, 64, 16, 16)
    _S = (32, 10, (16, 12, 8, 7), _IV_S, 32, 32, 8, 8)

    def __init__(self, kind, name, data=b"", *, digest_size=None, key=b"", salt=b"", person=b"", fanout=1, depth=1,
                 leaf_size=0, node_offset=0, node_depth=0, inner_size=0, last_node=False, usedforsecurity=True):
        bits, rounds, turns, iv, most, most_key, most_salt, most_person = kind
        if digest_size is None:
            digest_size = most
        if not 1 <= digest_size <= most:
            raise ValueError(f"digest_size must be between 1 and {most} bytes")
        for given, name_of, least, top in ((fanout, "fanout", 0, 255), (depth, "depth", 1, 255), (node_depth, "node_depth", 0, 255),
                                           (inner_size, "inner_size", 0, most)):
            if not least <= given <= top:
                raise ValueError(f"{name_of} must be between {least} and {top}")
        if leaf_size < 0 or node_offset < 0:
            raise ValueError("value must be positive")
        key, salt, person = _bytes_of(key), _bytes_of(salt), _bytes_of(person)
        if len(key) > most_key:
            raise ValueError(f"maximum key length is {most_key} bytes")
        if len(salt) > most_salt:
            raise ValueError(f"maximum salt length is {most_salt} bytes")
        if len(person) > most_person:
            raise ValueError(f"maximum person length is {most_person} bytes")
        self.name = name
        self._kind = kind
        self._size = digest_size
        self._block = 2 * most
        self._last_node = last_node
        word = bits // 8
        params = bytearray(8 * word)
        params[0] = digest_size
        params[1] = len(key)
        params[2] = fanout
        params[3] = depth
        params[4:8] = leaf_size.to_bytes(4, "little")
        if bits == 64:
            params[8:16] = node_offset.to_bytes(8, "little")
            params[16] = node_depth
            params[17] = inner_size
            params[32:32 + len(salt)] = salt
            params[48:48 + len(person)] = person
        else:
            params[8:14] = node_offset.to_bytes(6, "little")
            params[14] = node_depth
            params[15] = inner_size
            params[16:16 + len(salt)] = salt
            params[24:24 + len(person)] = person
        self._h = [iv[i] ^ int.from_bytes(params[word * i:word * i + word], "little") for i in range(8)]
        self._count = 0
        self._rest = b""
        if key:
            self._rest = key + bytes(self._block - len(key))
        self.update(data)

    @property
    def digest_size(self):
        return self._size

    @property
    def block_size(self):
        return self._block

    def _compress(self, h, block, count, last):
        bits, rounds, turns, iv = self._kind[0], self._kind[1], self._kind[2], self._kind[3]
        mask = (1 << bits) - 1
        word = bits // 8
        m = [int.from_bytes(block[word * i:word * i + word], "little") for i in range(16)]
        v = h[:] + list(iv)
        v[12] ^= count & mask
        v[13] ^= (count >> bits) & mask
        if last:
            v[14] ^= mask
            if self._last_node:
                v[15] ^= mask
        r1, r2, r3, r4 = turns
        for r in range(rounds):
            s = _SIGMA[r % 10]
            for i, (a, b, c, d) in enumerate(((0, 4, 8, 12), (1, 5, 9, 13), (2, 6, 10, 14), (3, 7, 11, 15),
                                               (0, 5, 10, 15), (1, 6, 11, 12), (2, 7, 8, 13), (3, 4, 9, 14))):
                x, y = m[s[2 * i]], m[s[2 * i + 1]]
                va = (v[a] + v[b] + x) & mask
                vd = v[d] ^ va
                vd = ((vd >> r1) | (vd << (bits - r1))) & mask
                vc = (v[c] + vd) & mask
                vb = v[b] ^ vc
                vb = ((vb >> r2) | (vb << (bits - r2))) & mask
                va = (va + vb + y) & mask
                vd ^= va
                vd = ((vd >> r3) | (vd << (bits - r3))) & mask
                vc = (vc + vd) & mask
                vb ^= vc
                vb = ((vb >> r4) | (vb << (bits - r4))) & mask
                v[a], v[b], v[c], v[d] = va, vb, vc, vd
        for i in range(8):
            h[i] ^= v[i] ^ v[i + 8]

    def update(self, data, /):
        data = self._rest + _bytes_of(data)
        block = self._block
        # The last block waits for digest(), which marks it.
        keep = len(data) % block or (block if data else 0)
        for at in range(0, len(data) - keep, block):
            self._count += block
            self._compress(self._h, data[at:at + block], self._count, False)
        self._rest = data[len(data) - keep:]

    def digest(self):
        h = self._h[:]
        rest = self._rest
        self._compress(h, rest + bytes(self._block - len(rest)), self._count + len(rest), True)
        word = self._kind[0] // 8
        return b"".join(w.to_bytes(word, "little") for w in h)[:self._size]

    def hexdigest(self):
        return self.digest().hex()

    def copy(self):
        made = _Blake2.__new__(type(self))
        made.name, made._kind, made._size, made._block, made._last_node = self.name, self._kind, self._size, self._block, self._last_node
        made._h = self._h[:]
        made._count = self._count
        made._rest = self._rest
        return made

    def __repr__(self):
        return f"<{self.name} _blake2.{self.name} object @ 0x{id(self):x}>"

class blake2b(_Blake2):
    SALT_SIZE = 16
    PERSON_SIZE = 16
    MAX_KEY_SIZE = 64
    MAX_DIGEST_SIZE = 64

    def __init__(self, data=b"", **kwargs):
        _Blake2.__init__(self, _Blake2._B, "blake2b", data, **kwargs)

class blake2s(_Blake2):
    SALT_SIZE = 8
    PERSON_SIZE = 8
    MAX_KEY_SIZE = 32
    MAX_DIGEST_SIZE = 32

    def __init__(self, data=b"", **kwargs):
        _Blake2.__init__(self, _Blake2._S, "blake2s", data, **kwargs)

_MADE = {"sha3_224": sha3_224, "sha3_256": sha3_256, "sha3_384": sha3_384, "sha3_512": sha3_512,
         "shake_128": shake_128, "shake_256": shake_256, "blake2b": blake2b, "blake2s": blake2s}
_PLAIN = {"md5": md5, "sha1": sha1, "sha224": sha224, "sha256": sha256, "sha384": sha384, "sha512": sha512}

def __get_builtin_constructor(name):
    found = _PLAIN.get(name) or _PLAIN.get(name.lower() if name.isupper() else name) or _MADE.get(name)
    if found is None:
        raise ValueError("unsupported hash type " + name)
    return found

from _rt import hash_digest_size, hash_block_size, hash_start, hash_update, hash_digest

algorithms_guaranteed = {"md5", "sha1", "sha224", "sha256", "sha384", "sha512"}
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

def new(name, data=b"", *, usedforsecurity=True):
    name = name.lower().replace("-", "")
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

import hashlib
for name in ["sha3_224", "sha3_256", "sha3_384", "sha3_512", "blake2b", "blake2s"]:
    for data in [b"", b"abc", b"x" * 135, b"y" * 136, b"z" * 300]:
        h = getattr(hashlib, name)(data)
        print(name, len(data), h.hexdigest()[:24], h.digest_size, h.block_size)
    h = hashlib.new(name)
    h.update(b"ab"); h.update(b"c" * 200)
    c = h.copy(); c.update(b"!")
    print(h.hexdigest()[:20], c.hexdigest()[:20])
print(hashlib.shake_128(b"abc").hexdigest(40), hashlib.shake_256(b"q" * 500).hexdigest(10))
print(hashlib.blake2b(b"m", digest_size=20, key=b"k", salt=b"s", person=b"p").hexdigest())
print(hashlib.blake2s(b"m" * 64, digest_size=16, key=b"key").hexdigest())
print(hashlib.blake2b(key=b"k").hexdigest()[:16], hashlib.blake2s(b"", key=b"k" * 32).hexdigest()[:16])

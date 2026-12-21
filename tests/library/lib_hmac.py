import hmac, hashlib
print(hmac.new(b"key", b"The quick brown fox", "sha256").hexdigest(), hmac.new(b"k" * 200, b"m", hashlib.sha1).hexdigest())
h = hmac.new(b"a", digestmod="md5"); h.update(b"x"); g = h.copy(); g.update(b"y"); print(h.hexdigest(), g.hexdigest(), h.name, h.digest_size, h.block_size)
print(hmac.digest(b"k", b"m", "sha512").hex(), hmac.compare_digest("abc", "abc"), hmac.compare_digest(b"a", b"b"))
print(hashlib.pbkdf2_hmac("sha256", b"password", b"salt", 100).hex(), hashlib.pbkdf2_hmac("sha1", b"p", b"s", 2, 50).hex())
try: hmac.new("x", b"", "md5")
except TypeError as e: print(e)

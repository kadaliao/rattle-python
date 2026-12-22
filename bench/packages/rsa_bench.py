# Signs and checks messages with pure-Python RSA: big integers.
import time
import rsa
n = 0xc8a2d6d3a3e8f3f8e4b5f7a7a1e6b6a2d0c9b7e5f3d1c8a6b4e2f0d8c6a4b2e0f8d6c4a2b0e8f6d4c2a0b8e6f4d2c0a8b6e4f2d0c8a6b4e2f0d8c6a4b2e0f8d6c5
p = 0xe8d6f4c2a0b8e6d4c2b0a8f6e4d2c0b8a6f4e2d0c8b6a4f2e0d8c6b4a2f0e8d6c4b2a0f8e6d4c2b0a8f6e4d2c0b8a6f4e2d0c8b6a4f2e0d8c6b4a2f0e8d6c5
# Two primes found once, so that each run does the same work
def prime_from(x):
    x |= 1
    while not rsa.prime.is_prime(x):
        x += 2
    return x
start = time.perf_counter()
P = prime_from(p >> 256 | 1 << 511)
Q = prime_from(n >> 256 | 1 << 511)
N, E = P * Q, 65537
D = rsa.common.inverse(E, (P - 1) * (Q - 1))
pub, priv = rsa.PublicKey(N, E), rsa.PrivateKey(N, E, D, P, Q)
ok = 0
for i in range(60):
    sig = rsa.sign(f"message {i}".encode(), priv, "SHA-256")
    ok += rsa.verify(f"message {i}".encode(), sig, pub) == "SHA-256"
print(ok, N.bit_length())
print(f"time {time.perf_counter() - start:.3f}")

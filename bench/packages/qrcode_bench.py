# Makes QR codes, which is all bit and list work in pure Python.
import time
import qrcode
start = time.perf_counter()
n = 0
for i in range(40):
    q = qrcode.QRCode(error_correction=qrcode.constants.ERROR_CORRECT_H)
    q.add_data(f"https://example.com/item/{i}?ref=" + "x" * (i * 3))
    q.make(fit=True)
    n += sum(map(sum, q.get_matrix()))
print(n)
print(f"time {time.perf_counter() - start:.3f}")

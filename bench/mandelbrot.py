chars = " .:-=+*%@"
iters = 1000
rows = []
for y in range(32):
    ci = y / 32 * 2.4 - 1.2
    line = ""
    for x in range(78):
        cr = x / 78 * 3.5 - 2.5
        zr = 0.0
        zi = 0.0
        n = 0
        while n < iters and zr * zr + zi * zi < 4.0:
            zr, zi = zr * zr - zi * zi + cr, 2.0 * zr * zi + ci
            n += 1
        if n == iters:
            line += "#"
        else:
            line += chars[n % len(chars)]
    rows.append(line)
for r in rows:
    print(r)

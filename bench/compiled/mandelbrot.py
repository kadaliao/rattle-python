# Floating point arithmetic.
def escape(cr, ci, limit):
    zr = 0.0
    zi = 0.0
    n = 0
    while n < limit and zr * zr + zi * zi < 4.0:
        zr, zi = zr * zr - zi * zi + cr, 2.0 * zr * zi + ci
        n += 1
    return n

def draw(width, height, limit):
    shades = " .:-=+*%@"
    for y in range(height):
        line = ""
        for x in range(width):
            n = escape(x / width * 3.5 - 2.5, y / height * 2.4 - 1.2, limit)
            line += "#" if n == limit else shades[n % len(shades)]
        print(line)

draw(100, 40, 8000)

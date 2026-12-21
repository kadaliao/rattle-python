// The module zlib: reading compressed data.

use crate::*;
use std::rc::Rc;

const LONGEST: usize = 15;

const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
const LENGTHS: [(u16, u8); 29] = [
    (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2),
    (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5),
    (227, 5), (258, 0),
];
const DISTANCES: [(u16, u8); 30] = [
    (1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5),
    (129, 6), (193, 6), (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11),
    (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13),
];

fn bad(text: &str) -> Exc {
    library_error("zlib.error", &format!("Error -3 while decompressing data: {}", text))
}

fn cut_off() -> Exc {
    library_error("zlib.error", "Error -5 while decompressing data: incomplete or truncated stream")
}

struct Codes {
    // For the next bits: the symbol and how many bits it has, or 0 for a longer code
    quick: Vec<u16>,
    // The bits that `quick` is for
    bits: u32,
    counts: [u16; LONGEST + 1],
    symbols: Vec<u16>,
    // Whether all bits are a code of some symbol
    full: bool,
}

// None if there are too many codes, or too few. A single code of one bit is allowed if `single` is set.
fn codes_of(lengths: &[u8], bits: u32, single: bool) -> Option<Codes> {
    let mut counts = [0u16; LONGEST + 1];
    for len in lengths.iter() {
        counts[*len as usize & 15] += 1;
    }
    counts[0] = 0;
    let mut left = 1i32;
    let mut starts = [0u16; LONGEST + 2];
    for len in 1..LONGEST + 1 {
        left = left * 2 - counts[len] as i32;
        if left < 0 {
            return None;
        }
        starts[len + 1] = starts[len] + counts[len];
    }
    let used = starts[LONGEST + 1];
    if used == 0 {
        // No codes at all are only an error when they are used. For code lengths, any bit then means 0, as in zlib.
        return Some(Codes { quick: vec![!single as u16; 1 << bits], bits, counts, symbols: Vec::new(), full: false });
    }
    if left > 0 && !(single && used == 1 && counts[1] == 1) {
        return None;
    }
    let mut symbols = vec![0u16; used as usize];
    for (symbol, len) in lengths.iter().enumerate() {
        if *len > 0 {
            let to = &mut starts[*len as usize & 15];
            symbols[*to as usize] = symbol as u16;
            *to += 1;
        }
    }
    let mut quick = vec![0u16; 1 << bits];
    let mut code = 0u32;
    let mut next = 0;
    for len in 1..bits + 1 {
        for _ in 0..counts[len as usize] {
            // Codes come with their first bit lowest.
            let mut at = (code.reverse_bits() >> (32 - len)) as usize;
            while at < quick.len() {
                quick[at] = symbols[next] << 4 | len as u16;
                at += 1 << len;
            }
            code += 1;
            next += 1;
        }
        code <<= 1;
    }
    Some(Codes { quick, bits, counts, symbols, full: left == 0 })
}

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    // The bits that were read and not used, the first one lowest
    held: u64,
    count: u32,
}

impl Bits<'_> {
    // Makes at least 56 bits ready, if there are so many.
    #[inline]
    fn fill(&mut self) {
        if let Some(rest) = self.data.get(self.at..) {
            if let Some(part) = rest.first_chunk::<8>() {
                self.held |= u64::from_le_bytes(*part) << self.count;
                let more = (63 - self.count) / 8;
                self.at += more as usize;
                self.count += more * 8;
                return;
            }
            for b in rest.iter() {
                if self.count > 55 {
                    return;
                }
                self.held |= (*b as u64) << self.count;
                self.count += 8;
                self.at += 1;
            }
        }
    }

    // Drops bits that `fill` made ready.
    #[inline]
    fn skip(&mut self, count: u32) -> R<()> {
        if count > self.count {
            return Err(cut_off());
        }
        self.held >>= count;
        self.count -= count;
        Ok(())
    }

    #[inline]
    fn ready(&mut self, count: u32) -> R<u32> {
        let out = self.held & ((1 << count) - 1);
        self.skip(count)?;
        Ok(out as u32)
    }

    fn take(&mut self, count: u32) -> R<u32> {
        self.fill();
        self.ready(count)
    }

    // Takes a code of at most 15 bits that `fill` made ready.
    #[inline]
    fn symbol(&mut self, codes: &Codes, what: &str) -> R<usize> {
        let quick = codes.quick[self.held as usize & ((1 << codes.bits) - 1)];
        if quick != 0 {
            self.skip((quick & 15) as u32)?;
            return Ok((quick >> 4) as usize);
        }
        self.long_symbol(codes, what)
    }

    fn long_symbol(&mut self, codes: &Codes, what: &str) -> R<usize> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..LONGEST + 1 {
            code |= (self.held >> (len - 1)) as i32 & 1;
            let count = codes.counts[len] as i32;
            if code - count < first {
                self.skip(len as u32)?;
                return Ok(match codes.symbols.get((index + code - first) as usize) {
                    Some(symbol) => *symbol as usize,
                    None => 0,
                });
            }
            index += count;
            first = (first + count) * 2;
            code *= 2;
        }
        Err(if codes.full && self.count < LONGEST as u32 || self.count == 0 { cut_off() } else { bad(what) })
    }

    // Goes on at the next whole byte.
    fn align(&mut self) {
        let part = self.count % 8;
        self.held >>= part;
        self.count -= part;
        self.at -= (self.count / 8) as usize;
        self.held = 0;
        self.count = 0;
    }

    fn bytes(&mut self, count: usize) -> R<&[u8]> {
        match self.data.get(self.at..self.at.saturating_add(count)) {
            Some(part) => {
                self.at += count;
                Ok(part)
            }
            None => Err(cut_off()),
        }
    }
}

fn block(bits: &mut Bits<'_>, out: &mut Vec<u8>, literals: &Codes, distances: &Codes, from: usize) -> R<()> {
    loop {
        // The longest pair takes 48 bits.
        bits.fill();
        let mut symbol = bits.symbol(literals, "invalid literal/length code")?;
        if symbol < 256 {
            out.push(symbol as u8);
            symbol = bits.symbol(literals, "invalid literal/length code")?;
            if symbol < 256 {
                out.push(symbol as u8);
                continue;
            }
            bits.fill();
        }
        if symbol == 256 {
            return Ok(());
        }
        let (len, extra) = match LENGTHS.get(symbol - 257) {
            Some(found) => *found,
            None => return Err(bad("invalid literal/length code")),
        };
        let len = len as usize + bits.ready(extra as u32)? as usize;
        let (far, extra) = match DISTANCES.get(bits.symbol(distances, "invalid distance code")?) {
            Some(found) => *found,
            None => return Err(bad("invalid distance code")),
        };
        let far = far as usize + bits.ready(extra as u32)? as usize;
        if far > out.len() - from {
            return Err(bad("invalid distance too far back"));
        }
        let start = out.len() - far;
        if far >= len {
            out.extend_from_within(start..start + len);
        } else if far == 1 {
            out.resize(out.len() + len, out[start]);
        } else {
            for i in start..start + len {
                out.push(out[i]);
            }
        }
    }
}

fn read_codes(bits: &mut Bits<'_>) -> R<(Codes, Codes)> {
    let (literals, distances) = (bits.take(5)? as usize + 257, bits.take(5)? as usize + 1);
    let count = bits.take(4)? as usize + 4;
    if literals > 286 || distances > 30 {
        return Err(bad("too many length or distance symbols"));
    }
    let mut lengths = [0u8; 320];
    for place in ORDER[..count].iter() {
        lengths[*place] = bits.take(3)? as u8;
    }
    let codes = match codes_of(&lengths[..19], 7, false) {
        Some(codes) => codes,
        None => return Err(bad("invalid code lengths set")),
    };
    lengths = [0; 320];
    let all = literals + distances;
    let mut at = 0;
    while at < all {
        bits.fill();
        let symbol = bits.symbol(&codes, "invalid code lengths set")?;
        if symbol < 16 {
            lengths[at] = symbol as u8;
            at += 1;
            continue;
        }
        let (value, times) = match symbol {
            16 if at == 0 => return Err(bad("invalid bit length repeat")),
            16 => (lengths[at - 1], 3 + bits.ready(2)?),
            17 => (0, 3 + bits.ready(3)?),
            _ => (0, 11 + bits.ready(7)?),
        };
        if at + times as usize > all {
            return Err(bad("invalid bit length repeat"));
        }
        for _ in 0..times {
            lengths[at] = value;
            at += 1;
        }
    }
    if lengths[256] == 0 {
        return Err(bad("invalid code -- missing end-of-block"));
    }
    match (codes_of(&lengths[..literals], 9, true), codes_of(&lengths[literals..all], 6, true)) {
        (Some(l), Some(d)) => Ok((l, d)),
        (None, _) => Err(bad("invalid literal/lengths set")),
        _ => Err(bad("invalid distances set")),
    }
}

fn fixed_codes() -> R<(Codes, Codes)> {
    let mut lengths = [8u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    match (codes_of(&lengths, 9, false), codes_of(&[5; 32], 5, false)) {
        (Some(l), Some(d)) => Ok((l, d)),
        _ => Err(bad("invalid literal/lengths set")),
    }
}

// Adds the data that starts at `bits` to `out`.
fn inflate(bits: &mut Bits<'_>, out: &mut Vec<u8>) -> R<()> {
    let from = out.len();
    loop {
        let head = bits.take(3)?;
        match head >> 1 {
            0 => {
                bits.align();
                let (len, check) = match bits.bytes(4)? {
                    [a, b, c, d] => (u16::from_le_bytes([*a, *b]), u16::from_le_bytes([*c, *d])),
                    _ => return Err(cut_off()),
                };
                if len != !check {
                    return Err(bad("invalid stored block lengths"));
                }
                out.extend_from_slice(bits.bytes(len as usize)?);
            }
            1 => {
                let (literals, distances) = fixed_codes()?;
                block(bits, out, &literals, &distances, from)?;
            }
            2 => {
                let (literals, distances) = read_codes(bits)?;
                block(bits, out, &literals, &distances, from)?;
            }
            _ => return Err(bad("invalid block type")),
        }
        if head & 1 == 1 {
            bits.align();
            return Ok(());
        }
    }
}

fn gzip_head(bits: &mut Bits<'_>) -> R<()> {
    let (method, flags) = match bits.bytes(10)? {
        [_, _, method, flags, ..] => (*method, *flags),
        _ => return Err(cut_off()),
    };
    if method != 8 {
        return Err(bad("unknown compression method"));
    }
    if flags & 0xe0 != 0 {
        return Err(bad("unknown header flags set"));
    }
    let start = bits.at - 10;
    if flags & 4 != 0 {
        let len = match bits.bytes(2)? {
            [a, b] => u16::from_le_bytes([*a, *b]),
            _ => 0,
        };
        bits.bytes(len as usize)?;
    }
    // The name and the comment, which end with 0
    for flag in [8, 16] {
        if flags & flag != 0 {
            while bits.bytes(1)? != &[0] {}
        }
    }
    if flags & 2 != 0 {
        let sum = crc32(&bits.data[start..bits.at], 0) as u16;
        if bits.bytes(2)? != &sum.to_le_bytes() {
            return Err(bad("header crc mismatch"));
        }
    }
    Ok(())
}

fn decompress(data: &[u8], wbits: i64) -> R<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len().saturating_mul(3));
    let mut bits = Bits { data, at: 0, held: 0, count: 0 };
    if wbits < 0 {
        inflate(&mut bits, &mut out)?;
        return Ok(out);
    }
    if wbits > 15 && data.starts_with(&[0x1f, 0x8b]) {
        gzip_head(&mut bits)?;
        inflate(&mut bits, &mut out)?;
        if bits.bytes(4)? != &crc32(&out, 0).to_le_bytes() {
            return Err(bad("incorrect data check"));
        }
        if bits.bytes(4)? != &(out.len() as u32).to_le_bytes() {
            return Err(bad("incorrect length check"));
        }
        return Ok(out);
    }
    let (method, flags) = match bits.bytes(2)? {
        [method, flags] => (*method as u32, *flags as u32),
        _ => return Err(cut_off()),
    };
    if (method << 8 | flags) % 31 != 0 || (16..32).contains(&wbits) {
        return Err(bad("incorrect header check"));
    }
    if method & 15 != 8 {
        return Err(bad("unknown compression method"));
    }
    let size = (method >> 4) + 8;
    let most = wbits & 15;
    if size > 15 || most != 0 && size as i64 > most {
        return Err(bad("invalid window size"));
    }
    if flags & 32 != 0 {
        return Err(library_error("zlib.error", "Error 2 while decompressing data"));
    }
    inflate(&mut bits, &mut out)?;
    if bits.bytes(4)? != &adler32(&out, 1).to_be_bytes() {
        return Err(bad("incorrect data check"));
    }
    Ok(out)
}

pub fn zlib_decompress(data: &V, wbits: i64) -> R<V> {
    if !matches!(wbits, -15..=-8 | 0 | 8..=15 | 16 | 24..=31 | 32 | 40..=47) {
        return Err(library_error("zlib.error", "Error -2 while preparing to decompress data: inconsistent stream state"));
    }
    with_bytes(data, |data| Ok(V::Bytes(Rc::new(decompress(data, wbits)?))))
}

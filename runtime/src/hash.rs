// The checksums of the modules hashlib, zlib and binascii.
//
// A hash that goes on is a bytearray: the words of the state, the count of all bytes and the bytes that
// don't fill a block yet.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

static SHA256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01,
    0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
    0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
    0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08,
    0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

static SHA512: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc, 0x3956c25bf348b538,
    0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118, 0xd807aa98a3030242, 0x12835b0145706fbe,
    0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2, 0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235,
    0xc19bf174cf692694, 0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5, 0x983e5152ee66dfab,
    0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4, 0xc6e00bf33da88fc2, 0xd5a79147930aa725,
    0x06ca6351e003826f, 0x142929670a0e6e70, 0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed,
    0x53380d139d95b3df, 0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30, 0xd192e819d6ef5218,
    0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8, 0x19a4c116b8d2d0c8, 0x1e376c085141ab53,
    0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8, 0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373,
    0x682e6ff3d6b2b8a3, 0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b, 0xca273eceea26619c,
    0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178, 0x06f067aa72176fba, 0x0a637dc5a2c898a6,
    0x113f9804bef90dae, 0x1b710b35131c471b, 0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc,
    0x431d67c49c100d4c, 0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];

static MD5: [u32; 64] = [
    0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613, 0xfd469501, 0x698098d8, 0x8b44f7af,
    0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193, 0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa,
    0xd62f105d, 0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed, 0xa9e3e905, 0xfcefa3f8,
    0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122, 0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70,
    0x289b7ec6, 0xeaa127fa, 0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244, 0x432aff97,
    0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1, 0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1,
    0xf7537e82, 0xbd3af235, 0x2ad7d2bb, 0xeb86d391,
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Md5,
    Sha1,
    // Words of 32 bits
    Sha2,
    // Words of 64 bits
    Sha2Long,
}

struct Method {
    kind: Kind,
    block: usize,
    digest: usize,
    start: [u64; 8],
}

fn method(name: &str) -> Option<Method> {
    let (kind, digest, start) = match name {
        "md5" => (Kind::Md5, 16, [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0, 0, 0, 0]),
        "sha1" => (Kind::Sha1, 20, [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0, 0, 0, 0]),
        "sha224" => (Kind::Sha2, 28, [
            0xc1059ed8, 0x367cd507, 0x3070dd17, 0xf70e5939, 0xffc00b31, 0x68581511, 0x64f98fa7, 0xbefa4fa4,
        ]),
        "sha256" => (Kind::Sha2, 32, [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
        ]),
        "sha384" => (Kind::Sha2Long, 48, [
            0xcbbb9d5dc1059ed8, 0x629a292a367cd507, 0x9159015a3070dd17, 0x152fecd8f70e5939,
            0x67332667ffc00b31, 0x8eb44a8768581511, 0xdb0c2e0d64f98fa7, 0x47b5481dbefa4fa4,
        ]),
        "sha512" => (Kind::Sha2Long, 64, [
            0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
            0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
        ]),
        _ => return None,
    };
    Some(Method { kind, block: if kind == Kind::Sha2Long { 128 } else { 64 }, digest, start })
}

#[inline]
fn word32(block: &[u8], i: usize, big: bool) -> u32 {
    match block.get(i * 4..) {
        Some(rest) => match rest.first_chunk::<4>() {
            Some(b) => if big { u32::from_be_bytes(*b) } else { u32::from_le_bytes(*b) },
            None => 0,
        },
        None => 0,
    }
}

#[inline]
fn word64(block: &[u8], i: usize) -> u64 {
    match block.get(i * 8..) {
        Some(rest) => match rest.first_chunk::<8>() {
            Some(b) => u64::from_be_bytes(*b),
            None => 0,
        },
        None => 0,
    }
}

// One round of 16 steps of MD5: the function of b, c and d, the place of the word and the turns
macro_rules! md5_round {
    ($w:ident, $a:ident, $b:ident, $c:ident, $d:ident, $from:expr, $turns:expr, $f:expr, $place:expr) => {
        for i in 0..4 {
            let i = i * 4;
            $a = $b.wrapping_add($a.wrapping_add($f($b, $c, $d)).wrapping_add(MD5[$from + i]).wrapping_add($w[$place(i) & 15]).rotate_left($turns.0));
            $d = $a.wrapping_add($d.wrapping_add($f($a, $b, $c)).wrapping_add(MD5[$from + i + 1]).wrapping_add($w[$place(i + 1) & 15]).rotate_left($turns.1));
            $c = $d.wrapping_add($c.wrapping_add($f($d, $a, $b)).wrapping_add(MD5[$from + i + 2]).wrapping_add($w[$place(i + 2) & 15]).rotate_left($turns.2));
            $b = $c.wrapping_add($b.wrapping_add($f($c, $d, $a)).wrapping_add(MD5[$from + i + 3]).wrapping_add($w[$place(i + 3) & 15]).rotate_left($turns.3));
        }
    };
}

fn md5_blocks(state: &mut [u32; 8], data: &[u8]) {
    for block in data.chunks_exact(64) {
        let mut w = [0u32; 16];
        for i in 0..16 {
            w[i] = word32(block, i, false);
        }
        let [mut a, mut b, mut c, mut d, ..] = *state;
        md5_round!(w, a, b, c, d, 0, (7, 12, 17, 22), |x: u32, y: u32, z: u32| z ^ (x & (y ^ z)), |i: usize| i);
        md5_round!(w, a, b, c, d, 16, (5, 9, 14, 20), |x: u32, y: u32, z: u32| (x & z).wrapping_add(y & !z), |i: usize| i * 5 + 1);
        md5_round!(w, a, b, c, d, 32, (4, 11, 16, 23), |x: u32, y: u32, z: u32| x ^ y ^ z, |i: usize| i * 3 + 5);
        md5_round!(w, a, b, c, d, 48, (6, 10, 15, 21), |x: u32, y: u32, z: u32| y ^ (x | !z), |i: usize| i * 7);
        for (s, x) in state.iter_mut().zip([a, b, c, d]) {
            *s = s.wrapping_add(x);
        }
    }
}

// 20 steps of SHA-1 with one function
macro_rules! sha1_round {
    ($w:ident, $a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $from:expr, $add:expr, $f:expr) => {
        for i in 0..4 {
            let i = $from + i * 5;
            $e = $a.rotate_left(5).wrapping_add($f($b, $c, $d)).wrapping_add($e).wrapping_add($add).wrapping_add($w[i]);
            $b = $b.rotate_left(30);
            $d = $e.rotate_left(5).wrapping_add($f($a, $b, $c)).wrapping_add($d).wrapping_add($add).wrapping_add($w[i + 1]);
            $a = $a.rotate_left(30);
            $c = $d.rotate_left(5).wrapping_add($f($e, $a, $b)).wrapping_add($c).wrapping_add($add).wrapping_add($w[i + 2]);
            $e = $e.rotate_left(30);
            $b = $c.rotate_left(5).wrapping_add($f($d, $e, $a)).wrapping_add($b).wrapping_add($add).wrapping_add($w[i + 3]);
            $d = $d.rotate_left(30);
            $a = $b.rotate_left(5).wrapping_add($f($c, $d, $e)).wrapping_add($a).wrapping_add($add).wrapping_add($w[i + 4]);
            $c = $c.rotate_left(30);
        }
    };
}

fn sha1_blocks(state: &mut [u32; 8], data: &[u8]) {
    for block in data.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = word32(block, i, true);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e, ..] = *state;
        sha1_round!(w, a, b, c, d, e, 0, 0x5a827999, |x: u32, y: u32, z: u32| z ^ (x & (y ^ z)));
        sha1_round!(w, a, b, c, d, e, 20, 0x6ed9eba1, |x: u32, y: u32, z: u32| x ^ y ^ z);
        sha1_round!(w, a, b, c, d, e, 40, 0x8f1bbcdc, |x: u32, y: u32, z: u32| (x & y).wrapping_add(z & (x ^ y)));
        sha1_round!(w, a, b, c, d, e, 60, 0xca62c1d6, |x: u32, y: u32, z: u32| x ^ y ^ z);
        for (s, x) in state.iter_mut().zip([a, b, c, d, e]) {
            *s = s.wrapping_add(x);
        }
    }
}

macro_rules! sha2_step {
    ($big0:expr, $big1:expr, $table:ident, $w:ident,
     $a:ident, $b:ident, $c:ident, $d:ident, $e:ident, $f:ident, $g:ident, $h:ident, $i:expr) => {
        let s1 = $e.rotate_right($big1.0) ^ $e.rotate_right($big1.1) ^ $e.rotate_right($big1.2);
        let one = $h.wrapping_add(s1).wrapping_add($g ^ ($e & ($f ^ $g))).wrapping_add($table[$i]).wrapping_add($w[$i]);
        let s0 = $a.rotate_right($big0.0) ^ $a.rotate_right($big0.1) ^ $a.rotate_right($big0.2);
        $d = $d.wrapping_add(one);
        $h = one.wrapping_add(s0).wrapping_add(($a & $b).wrapping_add($c & ($a ^ $b)));
    };
}

// SHA-2 for one size of words
macro_rules! sha2 {
    ($name:ident, $word:ty, $table:ident, $rounds:expr, $read:expr, $block:expr, $big0:expr, $big1:expr, $small0:expr, $small1:expr) => {
        fn $name(state: &mut [$word; 8], data: &[u8]) {
            for block in data.chunks_exact($block) {
                let mut w = [0 as $word; $rounds];
                for i in 0..16 {
                    w[i] = $read(block, i);
                }
                for i in 16..$rounds {
                    let (x, y) = (w[i - 15], w[i - 2]);
                    let x = x.rotate_right($small0.0) ^ x.rotate_right($small0.1) ^ (x >> $small0.2);
                    let y = y.rotate_right($small1.0) ^ y.rotate_right($small1.1) ^ (y >> $small1.2);
                    w[i] = w[i - 16].wrapping_add(x).wrapping_add(w[i - 7]).wrapping_add(y);
                }
                let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
                for i in 0..$rounds / 8 {
                    let i = i * 8;
                    sha2_step!($big0, $big1, $table, w, a, b, c, d, e, f, g, h, i);
                    sha2_step!($big0, $big1, $table, w, h, a, b, c, d, e, f, g, i + 1);
                    sha2_step!($big0, $big1, $table, w, g, h, a, b, c, d, e, f, i + 2);
                    sha2_step!($big0, $big1, $table, w, f, g, h, a, b, c, d, e, i + 3);
                    sha2_step!($big0, $big1, $table, w, e, f, g, h, a, b, c, d, i + 4);
                    sha2_step!($big0, $big1, $table, w, d, e, f, g, h, a, b, c, i + 5);
                    sha2_step!($big0, $big1, $table, w, c, d, e, f, g, h, a, b, i + 6);
                    sha2_step!($big0, $big1, $table, w, b, c, d, e, f, g, h, a, i + 7);
                }
                for (s, x) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
                    *s = s.wrapping_add(x);
                }
            }
        }
    };
}

fn word32_big(block: &[u8], i: usize) -> u32 {
    word32(block, i, true)
}

sha2!(sha256_blocks, u32, SHA256, 64, word32_big, 64, (2, 13, 22), (6, 11, 25), (7, 18, 3), (17, 19, 10));
sha2!(sha512_blocks, u64, SHA512, 80, word64, 128, (28, 34, 39), (14, 18, 41), (1, 8, 7), (19, 61, 6));

// `data` is whole blocks.
fn add_blocks(kind: Kind, state: &mut [u64; 8], data: &[u8]) {
    if kind == Kind::Sha2Long {
        return sha512_blocks(state, data);
    }
    let mut short = [0u32; 8];
    for (to, from) in short.iter_mut().zip(state.iter()) {
        *to = *from as u32;
    }
    match kind {
        Kind::Md5 => md5_blocks(&mut short, data),
        Kind::Sha1 => sha1_blocks(&mut short, data),
        _ => sha256_blocks(&mut short, data),
    }
    for (to, from) in state.iter_mut().zip(short) {
        *to = from as u64;
    }
}

// The state with the last bytes, which don't fill a block, as a digest
fn digest_of(m: &Method, state: &[u64; 8], rest: &[u8], count: u64) -> Vec<u8> {
    let long = m.kind == Kind::Sha2Long;
    let mut state = *state;
    let mut last = Vec::with_capacity(2 * m.block);
    last.extend_from_slice(rest);
    last.push(0x80);
    // The count of bits takes 16 bytes of a long block, but never needs more than 8 of them.
    let room = if long { 16 } else { 8 };
    while last.len() % m.block != m.block - room {
        last.push(0);
    }
    last.resize(last.len() + room - 8, 0);
    let bits = count.wrapping_mul(8);
    last.extend_from_slice(&if m.kind == Kind::Md5 { bits.to_le_bytes() } else { bits.to_be_bytes() });
    add_blocks(m.kind, &mut state, &last);
    let mut out = Vec::with_capacity(64);
    for w in state {
        if long {
            out.extend_from_slice(&w.to_be_bytes());
        } else if m.kind == Kind::Md5 {
            out.extend_from_slice(&(w as u32).to_le_bytes());
        } else {
            out.extend_from_slice(&(w as u32).to_be_bytes());
        }
    }
    out.truncate(m.digest);
    out
}

fn known(name: &Str) -> R<Method> {
    match method(name.as_str()) {
        Some(m) => Ok(m),
        None => Err(value_error(&format!("unsupported hash type {}", name.as_str()))),
    }
}

fn data_bytes<T>(data: &V, f: impl FnOnce(&[u8]) -> R<T>) -> R<T> {
    if let V::Str(_) = plain(data) {
        return Err(type_error("Strings must be encoded before hashing"));
    }
    match data {
        V::Bytes(_) | V::ByteArray(_) | V::Inst(_) | V::Obj(_) => with_bytes(data, f),
        _ => Err(type_error("object supporting the buffer API required")),
    }
}

const HEAD: usize = 72;

fn state_of(kept: &[u8]) -> [u64; 8] {
    let mut state = [0u64; 8];
    for i in 0..8 {
        state[i] = word64(kept, i);
    }
    state
}

pub fn hash_digest_size(name: &Str) -> R<i64> {
    Ok(known(name)?.digest as i64)
}

pub fn hash_block_size(name: &Str) -> R<i64> {
    Ok(known(name)?.block as i64)
}

// The state of a new hash that got some data
pub fn hash_start(name: &Str, data: &V) -> R<V> {
    let m = known(name)?;
    let mut out = Vec::with_capacity(HEAD + m.block);
    for w in m.start {
        out.extend_from_slice(&w.to_be_bytes());
    }
    out.extend_from_slice(&[0; 8]);
    data_bytes(data, |data| {
        add_data(&m, &mut out, data);
        Ok(())
    })?;
    Ok(V::ByteArray(Rc::new(RefCell::new(out))))
}

fn add_data(m: &Method, kept: &mut Vec<u8>, data: &[u8]) {
    let count = word64(kept, 8).wrapping_add(data.len() as u64);
    let missing = (HEAD + m.block).saturating_sub(kept.len());
    if data.len() < missing {
        kept.extend_from_slice(data);
    } else {
        let mut state = state_of(kept);
        let mut data = data;
        if missing < m.block {
            kept.extend_from_slice(&data[..missing]);
            data = &data[missing..];
            add_blocks(m.kind, &mut state, &kept[HEAD..]);
        }
        let whole = data.len() / m.block * m.block;
        add_blocks(m.kind, &mut state, &data[..whole]);
        for (to, w) in kept.chunks_exact_mut(8).zip(state) {
            to.copy_from_slice(&w.to_be_bytes());
        }
        kept.truncate(HEAD);
        kept.extend_from_slice(&data[whole..]);
    }
    if let Some(to) = kept.get_mut(HEAD - 8..HEAD) {
        to.copy_from_slice(&count.to_be_bytes());
    }
}

pub fn hash_update(name: &Str, kept: &V, data: &V) -> R<()> {
    let m = known(name)?;
    let kept = match kept {
        V::ByteArray(b) => b,
        _ => return Err(type_error("not a hash")),
    };
    data_bytes(data, |data| {
        add_data(&m, &mut kept.borrow_mut(), data);
        Ok(())
    })
}

pub fn hash_digest(name: &Str, kept: &V) -> R<V> {
    let m = known(name)?;
    with_bytes(kept, |kept| {
        let (state, count) = (state_of(kept), word64(kept, 8));
        let rest = match kept.get(HEAD..) {
            Some(rest) => rest,
            None => &[],
        };
        Ok(V::Bytes(Rc::new(digest_of(&m, &state, rest, count))))
    })
}

// CRC-32, 16 bytes at a time

thread_local! {
    static CRC: Cell<Option<&'static Vec<[u32; 256]>>> = const { Cell::new(None) };
}

fn crc_tables() -> &'static Vec<[u32; 256]> {
    if let Some(tables) = CRC.with(|c| c.get()) {
        return tables;
    }
    let mut first = [0u32; 256];
    for (i, to) in first.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb88320 ^ (c >> 1) } else { c >> 1 };
        }
        *to = c;
    }
    let mut all = vec![first];
    for i in 1..16 {
        let mut next = [0u32; 256];
        for (to, before) in next.iter_mut().zip(all[i - 1].iter()) {
            *to = (before >> 8) ^ first[*before as usize & 255];
        }
        all.push(next);
    }
    let made: &'static Vec<[u32; 256]> = Box::leak(Box::new(all));
    CRC.with(|c| c.set(Some(made)));
    made
}

pub fn crc32(data: &[u8], start: u32) -> u32 {
    let mut c = !start;
    let mut rest = data;
    if let [t0, t1, t2, t3, t4, t5, t6, t7, t8, t9, t10, t11, t12, t13, t14, t15] = crc_tables().as_slice() {
        while let Some(part) = rest.first_chunk::<16>() {
            let x = u128::from_le_bytes(*part);
            let (x, y) = (x as u64 ^ c as u64, (x >> 64) as u64);
            let at = |x: u64, shift: u32| (x >> shift) as usize & 255;
            c = t15[at(x, 0)] ^ t14[at(x, 8)] ^ t13[at(x, 16)] ^ t12[at(x, 24)]
                ^ t11[at(x, 32)] ^ t10[at(x, 40)] ^ t9[at(x, 48)] ^ t8[at(x, 56)]
                ^ t7[at(y, 0)] ^ t6[at(y, 8)] ^ t5[at(y, 16)] ^ t4[at(y, 24)]
                ^ t3[at(y, 32)] ^ t2[at(y, 40)] ^ t1[at(y, 48)] ^ t0[at(y, 56)];
            rest = &rest[16..];
        }
        for b in rest.iter() {
            c = t0[(c ^ *b as u32) as usize & 255] ^ (c >> 8);
        }
    }
    !c
}

pub fn adler32(data: &[u8], start: u32) -> u32 {
    let (mut a, mut b) = (start & 0xffff, start >> 16);
    // So many bytes at once can't overflow the sums.
    for part in data.chunks(5536) {
        let blocks = part.chunks_exact(32);
        let rest = blocks.remainder();
        for block in blocks {
            let (mut sum, mut weighed) = (0u32, 0u32);
            for (i, x) in block.iter().enumerate() {
                sum += *x as u32;
                weighed += *x as u32 * (32 - i as u32);
            }
            b = b.wrapping_add(a.wrapping_mul(32)).wrapping_add(weighed);
            a = a.wrapping_add(sum);
        }
        for x in rest.iter() {
            a = a.wrapping_add(*x as u32);
            b = b.wrapping_add(a);
        }
        a %= 65521;
        b %= 65521;
    }
    b << 16 | a
}

// The start value may be any int; its low 32 bits count.
fn start_of(v: &V) -> R<u32> {
    Ok(match v {
        V::Int(i) => *i as u32,
        V::Big(b) => match b.bytes(4).first_chunk::<4>() {
            Some(part) => u32::from_le_bytes(*part),
            None => 0,
        },
        _ => to_index(v)? as u32,
    })
}

pub fn zlib_crc32(data: &V, start: &V) -> R<i64> {
    let start = start_of(start)?;
    with_bytes(data, |data| Ok(crc32(data, start) as i64))
}

pub fn zlib_adler32(data: &V, start: &V) -> R<i64> {
    let start = start_of(start)?;
    with_bytes(data, |data| Ok(adler32(data, start) as i64))
}

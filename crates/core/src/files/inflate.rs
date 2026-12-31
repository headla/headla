//! DEFLATE and zlib (RFC 1951 and 1950), read in plain Rust (issue #3): what a PNG picture is compressed with. It is the decoder of the algorithm of
//! zlib's `puff.c`: bits are read one at a time and a Huffman code is found by counting. It stops at `limit` bytes of output, so a small file that
//! unpacks to gigabytes is refused and not unpacked. The reader of the bits and of a code is also what the check of a lossless WebP uses (issue
//! #1083): that format packs its bits and its codes the same way.

/// A reader of the bits of a byte string, the lowest bit of a byte first.
#[derive(Debug)]
pub(crate) struct Bits<'a> {
    data: &'a [u8],
    at: usize,
    bit: u8,
}

impl<'a> Bits<'a> {
    /// The bits of `data`, from its first byte.
    pub(crate) fn new(data: &'a [u8]) -> Bits<'a> {
        Bits {
            data,
            at: 0,
            bit: 0,
        }
    }

    fn one(&mut self) -> Option<u32> {
        let byte = *self.data.get(self.at)?;
        let value = u32::from((byte >> self.bit) & 1);
        self.bit += 1;
        if self.bit == 8 {
            self.bit = 0;
            self.at += 1;
        }
        Some(value)
    }

    /// `n` bits, the first read is the lowest; None when there are fewer.
    pub(crate) fn many(&mut self, n: u32) -> Option<u32> {
        let mut out = 0;
        for i in 0..n {
            out |= self.one()? << i;
        }
        Some(out)
    }

    /// Skip to the next byte.
    fn align(&mut self) {
        if self.bit != 0 {
            self.bit = 0;
            self.at += 1;
        }
    }
}

/// A Huffman code by the number of codes of each length and the symbols in the order of their codes.
#[derive(Debug)]
pub(crate) struct Huffman {
    count: [u16; 16],
    symbol: Vec<u16>,
}

impl Huffman {
    /// The code of these lengths (0: the symbol is not used); None when the lengths over-subscribe the code.
    pub(crate) fn new(lengths: &[u8]) -> Option<Huffman> {
        let mut count = [0u16; 16];
        for &l in lengths {
            count[usize::from(l)] += 1;
        }
        let mut left: i32 = 1;
        for taken in &count[1..] {
            left = (left << 1) - i32::from(*taken);
            if left < 0 {
                return None;
            }
        }
        let mut offset = [0u16; 16];
        for len in 1..15 {
            offset[len + 1] = offset[len] + count[len];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[usize::from(offset[usize::from(l)])] = s as u16;
                offset[usize::from(l)] += 1;
            }
        }
        Some(Huffman { count, symbol })
    }

    /// The next symbol; None when the bits end or are no code.
    pub(crate) fn decode(&self, bits: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= bits.one()? as i32;
            let count = i32::from(self.count[len]);
            if code - count < first {
                return self.symbol.get((index + (code - first)) as usize).copied();
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        None
    }
}

/// The first length of each length code 257 to 285 (RFC 1951, 3.2.5); the self-test's PNG reader uses these tables too.
pub const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
/// The extra bits of each length code.
pub const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
/// The first distance of each distance code.
pub const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
/// The extra bits of each distance code.
pub const DISTANCE_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// The order the lengths of the code-length code come in.
pub const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// The codes of a block that has fixed ones.
fn fixed() -> Option<(Huffman, Huffman)> {
    let mut lengths = [8u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Some((Huffman::new(&lengths)?, Huffman::new(&[5u8; 30])?))
}

/// The codes a dynamic block brings in its head.
fn dynamic(bits: &mut Bits) -> Option<(Huffman, Huffman)> {
    let (literals, distances, heads) = (
        bits.many(5)? as usize + 257,
        bits.many(5)? as usize + 1,
        bits.many(4)? as usize + 4,
    );
    if literals > 286 || distances > 30 {
        return None;
    }
    let mut head = [0u8; 19];
    for &slot in ORDER.iter().take(heads) {
        head[slot] = bits.many(3)? as u8;
    }
    let coder = Huffman::new(&head)?;
    let mut lengths = vec![0u8; literals + distances];
    let mut at = 0;
    while at < lengths.len() {
        let symbol = coder.decode(bits)?;
        let (value, times) = match symbol {
            0..=15 => (symbol as u8, 1),
            16 => (
                *lengths.get(at.checked_sub(1)?)?,
                3 + bits.many(2)? as usize,
            ),
            17 => (0, 3 + bits.many(3)? as usize),
            _ => (0, 11 + bits.many(7)? as usize),
        };
        if at + times > lengths.len() {
            return None;
        }
        lengths[at..at + times].fill(value);
        at += times;
    }
    Some((
        Huffman::new(&lengths[..literals])?,
        Huffman::new(&lengths[literals..])?,
    ))
}

/// The symbols of one block with its two codes.
fn codes(
    bits: &mut Bits,
    out: &mut Vec<u8>,
    (lit, dist): (&Huffman, &Huffman),
    limit: usize,
) -> Option<()> {
    loop {
        let symbol = usize::from(lit.decode(bits)?);
        match symbol {
            0..=255 => out.push(symbol as u8),
            256 => return Some(()),
            257..=285 => {
                let s = symbol - 257;
                let length =
                    usize::from(LENGTH_BASE[s]) + bits.many(u32::from(LENGTH_EXTRA[s]))? as usize;
                let d = usize::from(dist.decode(bits)?);
                let distance = usize::from(*DISTANCE_BASE.get(d)?)
                    + bits.many(u32::from(*DISTANCE_EXTRA.get(d)?))? as usize;
                if distance > out.len() {
                    return None;
                }
                for _ in 0..length {
                    out.push(out[out.len() - distance]);
                }
            }
            _ => return None,
        }
        if out.len() > limit {
            return None;
        }
    }
}

/// The bytes a raw DEFLATE stream unpacks to; None for a stream that is damaged or unpacks to more than `limit` bytes.
pub fn deflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut bits = Bits::new(data);
    let mut out = Vec::new();
    loop {
        let last = bits.one()? == 1;
        match bits.many(2)? {
            0 => {
                bits.align();
                let (len, not) = (bits.many(16)?, bits.many(16)?);
                if len != !not & 0xFFFF {
                    return None;
                }
                let end = bits.at.checked_add(len as usize)?;
                out.extend_from_slice(data.get(bits.at..end)?);
                bits.at = end;
                if out.len() > limit {
                    return None;
                }
            }
            1 => {
                let (lit, dist) = fixed()?;
                codes(&mut bits, &mut out, (&lit, &dist), limit)?;
            }
            2 => {
                let (lit, dist) = dynamic(&mut bits)?;
                codes(&mut bits, &mut out, (&lit, &dist), limit)?;
            }
            _ => return None,
        }
        if last {
            return Some(out);
        }
    }
}

/// The bytes a zlib stream (a two-byte head, DEFLATE, a checksum) unpacks to; the checksum is not checked, the PNG chunk around it has its own.
pub fn zlib(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let head = u16::from_be_bytes([*data.first()?, *data.get(1)?]);
    // Method 8 (DEFLATE), a window of at most 32 KiB, a head that is a multiple of 31, and no preset dictionary.
    let sound = head & 0x0F00 == 0x0800 && head >> 12 <= 7 && head % 31 == 0 && head & 0x20 == 0;
    deflate(data.get(2..)?, limit).filter(|_| sound)
}

#[cfg(test)]
#[path = "inflate_tests.rs"]
mod tests;

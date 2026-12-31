//! Read a zlib stream (RFC 1950 and 1951: stored, fixed and dynamic Huffman blocks). It exists so
//! that `--compare` can read PNG files without a dependency; the checksum is not checked, because a
//! damaged file shows as a failed decode or as a difference.

use headla::libs::core::files::inflate::{
    DISTANCE_BASE, DISTANCE_EXTRA, LENGTH_BASE, LENGTH_EXTRA, ORDER as CODE_LENGTH_ORDER,
};

/// A canonical Huffman code: how many codes have each length, and the symbols in code order.
struct Huffman {
    count: [u16; 16],
    symbol: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Huffman {
        let mut count = [0u16; 16];
        for &l in lengths {
            count[usize::from(l)] += 1;
        }
        let mut offsets = [0usize; 16];
        for len in 1..15 {
            offsets[len + 1] = offsets[len] + usize::from(count[len]);
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[offsets[usize::from(l)]] = sym as u16;
                offsets[usize::from(l)] += 1;
            }
        }
        Huffman { count, symbol }
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
    buf: u32,
    have: u32,
}

impl Reader<'_> {
    fn bits(&mut self, need: u32) -> Result<u32, String> {
        while self.have < need {
            let byte = *self
                .data
                .get(self.pos)
                .ok_or("the compressed data ends early")?;
            self.pos += 1;
            self.buf |= u32::from(byte) << self.have;
            self.have += 8;
        }
        let value = self.buf & ((1u32 << need) - 1);
        self.buf >>= need;
        self.have -= need;
        Ok(value)
    }

    fn decode(&mut self, h: &Huffman) -> Result<usize, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= self.bits(1)? as i32;
            let count = i32::from(h.count[len]);
            if code - count < first {
                let at = (index + (code - first)) as usize;
                return h
                    .symbol
                    .get(at)
                    .map(|s| usize::from(*s))
                    .ok_or_else(|| "bad code".into());
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("a code that is not in the table".into())
    }
}

fn stored(r: &mut Reader, out: &mut Vec<u8>) -> Result<(), String> {
    r.buf = 0;
    r.have = 0;
    let head = r
        .data
        .get(r.pos..r.pos + 4)
        .ok_or("a stored block ends early")?;
    let len = usize::from(u16::from_le_bytes([head[0], head[1]]));
    r.pos += 4;
    let block = r
        .data
        .get(r.pos..r.pos + len)
        .ok_or("a stored block ends early")?;
    out.extend_from_slice(block);
    r.pos += len;
    Ok(())
}

fn codes(
    r: &mut Reader,
    out: &mut Vec<u8>,
    lit: &Huffman,
    dist: &Huffman,
    max: usize,
) -> Result<(), String> {
    loop {
        let sym = r.decode(lit)?;
        if sym < 256 {
            out.push(sym as u8);
        } else if sym == 256 {
            return Ok(());
        } else {
            let i = sym - 257;
            let len = usize::from(*LENGTH_BASE.get(i).ok_or("bad length code")?)
                + r.bits(u32::from(LENGTH_EXTRA[i]))? as usize;
            let d = r.decode(dist)?;
            let base = usize::from(*DISTANCE_BASE.get(d).ok_or("bad distance code")?);
            let back = base + r.bits(u32::from(DISTANCE_EXTRA[d]))? as usize;
            if back > out.len() {
                return Err("a copy reaches before the start".into());
            }
            for _ in 0..len {
                out.push(out[out.len() - back]);
            }
        }
        if out.len() > max {
            return Err("the picture is larger than the limit".into());
        }
    }
}

fn fixed() -> (Huffman, Huffman) {
    let mut lengths = [8u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    (Huffman::new(&lengths), Huffman::new(&[5u8; 30]))
}

fn dynamic(r: &mut Reader) -> Result<(Huffman, Huffman), String> {
    let nlen = r.bits(5)? as usize + 257;
    let ndist = r.bits(5)? as usize + 1;
    let ncode = r.bits(4)? as usize + 4;
    let mut lengths = [0u8; 19];
    for &slot in CODE_LENGTH_ORDER.iter().take(ncode) {
        lengths[slot] = r.bits(3)? as u8;
    }
    let table = Huffman::new(&lengths);
    let mut all: Vec<u8> = Vec::with_capacity(nlen + ndist);
    while all.len() < nlen + ndist {
        let sym = r.decode(&table)?;
        let (value, repeat) = match sym {
            0..=15 => (sym as u8, 1),
            16 => (
                *all.last().ok_or("a repeat with nothing before it")?,
                3 + r.bits(2)? as usize,
            ),
            17 => (0, 3 + r.bits(3)? as usize),
            _ => (0, 11 + r.bits(7)? as usize),
        };
        all.extend(std::iter::repeat_n(value, repeat));
    }
    if all.len() > nlen + ndist {
        return Err("the code lengths overrun".into());
    }
    Ok((Huffman::new(&all[..nlen]), Huffman::new(&all[nlen..])))
}

/// The bytes inside a zlib stream; fails when the stream is damaged or would be larger than `max`.
pub fn zlib_decode(data: &[u8], max: usize) -> Result<Vec<u8>, String> {
    if data.len() < 2 || data[0] & 0x0f != 8 {
        return Err("not a zlib stream".into());
    }
    let mut r = Reader {
        data,
        pos: 2,
        buf: 0,
        have: 0,
    };
    let mut out = Vec::new();
    loop {
        let last = r.bits(1)? == 1;
        match r.bits(2)? {
            0 => stored(&mut r, &mut out)?,
            1 => {
                let (lit, dist) = fixed();
                codes(&mut r, &mut out, &lit, &dist, max)?;
            }
            2 => {
                let (lit, dist) = dynamic(&mut r)?;
                codes(&mut r, &mut out, &lit, &dist, max)?;
            }
            _ => return Err("a block of an unknown kind".into()),
        }
        if last {
            return Ok(out);
        }
    }
}

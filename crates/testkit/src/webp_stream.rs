//! A writer of lossless WebP streams for the tests (issue #1083): it packs the parts of a stream that no program writes, such as 65,536 groups
//! of code tables. It follows the WebP lossless bitstream specification and shares no code with the reader it tests.

/// The order in which the lengths of the code of the code lengths are stored.
const ORDER: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

/// Bits, the lowest bit of a byte first.
#[derive(Debug, Default)]
pub struct Stream {
    pub bytes: Vec<u8>,
    used: usize,
}

impl Stream {
    /// The `n` lowest bits of `value`, the lowest first.
    pub fn put(&mut self, value: usize, n: usize) -> &mut Self {
        for i in 0..n {
            if self.used.is_multiple_of(8) {
                self.bytes.push(0);
            }
            let last = self.bytes.len() - 1;
            self.bytes[last] |= (((value >> i) & 1) as u8) << (self.used % 8);
            self.used += 1;
        }
        self
    }

    /// A code of one symbol, which takes no bits when it is read.
    pub fn one(&mut self, symbol: usize) -> &mut Self {
        self.put(0b101, 3).put(symbol, 8)
    }

    /// A code whose symbols 0, 1, 2 … have these `lengths` (1 to 15), the symbols after them none.
    pub fn code(&mut self, lengths: &[usize]) -> &mut Self {
        // The code of the lengths themselves: all sixteen (0 to 15) have 4 bits, so length n is the code n, its highest bit first.
        self.put(0, 1).put(15, 4);
        for slot in ORDER {
            self.put(if slot < 16 { 4 } else { 0 }, 3);
        }
        self.put(1, 1).put(4, 3).put(lengths.len() - 2, 10);
        for n in lengths {
            self.put((n.reverse_bits() >> (usize::BITS - 4)) & 15, 4);
        }
        self
    }

    /// The stream as a plain WebP of `width` by `height` pixels, with 1024 zero bytes after it for the pixels.
    pub fn webp(&self, (width, height): (usize, usize)) -> Vec<u8> {
        let mut head = Stream::default();
        head.put(0x2F, 8).put(width - 1, 14).put(height - 1, 14);
        head.put(0, 4);
        let body = [&head.bytes[..], &self.bytes, &[0; 1024][..]].concat();
        let len = (body.len() as u32).to_le_bytes();
        let all = (body.len() as u32 + 12).to_le_bytes();
        [b"RIFF", &all[..], b"WEBPVP8L", &len, &body].concat()
    }
}

/// The start of a picture that says it has `groups` groups of code tables: no transform, no colour cache, then a picture of the groups in which
/// every block of 4 by 4 pixels uses the last one.
pub fn grouped(groups: usize) -> Stream {
    let mut s = Stream::default();
    s.put(0, 1).put(0, 1).put(1, 1).put(0, 3).put(0, 1);
    let last = groups - 1;
    s.one(last & 255).one(last >> 8).one(0).one(0).one(0);
    s
}

/// The lengths of a code whose longest codes have `most` bits, with as few symbols as there can be.
pub fn deep(most: usize) -> Vec<usize> {
    (1..=most).chain([most]).collect()
}

/// A lossless WebP of this size whose every pixel is the same half see-through red (220, 60, 40, 128): each code has one symbol, so the pixels
/// take no bits and a picture of any size is a kilobyte (issue #1191).
pub fn see_through(size: (usize, usize)) -> Vec<u8> {
    let mut s = Stream::default();
    // No transform, no colour cache, one group of tables: green, red, blue, alpha, distance.
    s.put(0, 3).one(60).one(220).one(40).one(128).one(0);
    let mut webp = s.webp(size);
    // The bit after the size says that the picture has alpha.
    webp[24] |= 0x10;
    webp
}

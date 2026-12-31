//! The memory of the code tables of a lossless WebP, counted before the decoder builds them (issue #1083). A lossless frame may say that it uses
//! up to 65,536 groups of five tables, whatever its size in pixels, and the decoder (`image-webp` 0.2.5) builds and keeps all of them: a file of
//! 6 MB with a picture of 10 by 10 pixels made it hold 700 MB. The number of groups is inside the packed data, so [`tables`] reads the stream as far as
//! the tables of the picture itself: the transforms, the picture that gives each block its group (only its largest number counts) and the
//! lengths of the codes. It keeps no pixels and builds no table. Where the decoder reads a stream in another way than the specification says,
//! the stream is refused, so a file cannot show this reader fewer tables than the decoder builds. The words are those of the WebP
//! lossless bitstream specification. It is here and not beside the codec, in a registry folder, because the merge gate changes no code there.

use super::inflate::Bits;
use codes::{table, Code};

mod codes;

/// What is wrong with a stream that cannot be read.
pub const DAMAGED: &str = "it is damaged or not a picture of its type";

/// The most bytes the tables of one frame may take: 32 MB. A picture of 16 million pixels whose every block has colours of its own, written by
/// libwebp, took 8 MB, so one of 52 million, the most a WebP may have (issue #1072), takes about 26 MB at the same rate.
const MOST: usize = 32_000_000;

/// What is wrong with a stream whose tables take more than that.
pub const TOO_MANY: &str = "it is packed in a way that takes too much memory to read";

/// The symbols of the five codes of a group: green (with 24 lengths of a copy; the colours of a cache come on top), red, blue, alpha, distance.
const SYMBOLS: [usize; 5] = [256 + 24, 256, 256, 256, 40];

/// The order the lengths of the code of the code lengths come in.
const ORDER: [usize; 19] = [
    17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
];

type Read<T> = Result<T, &'static str>;

/// The bytes the codes of the lossless `stream` of a picture of this size take in the decoder; an error when they are more than [`MOST`].
pub fn tables(stream: &[u8], (width, height): (usize, usize)) -> Read<usize> {
    let bits = Bits::new(stream);
    let mut walk = Walk { bits, held: 0 };
    let width = walk.transforms(width, height)?;
    let cache = walk.cache()?;
    let groups = if walk.flag()? {
        let side = walk.many(3)? + 2;
        walk.image(blocks(width, side), blocks(height, side))?
    } else {
        1
    };
    for _ in 0..groups {
        walk.group(cache)?;
    }
    Ok(walk.held)
}

/// How many blocks of 2^`bits` pixels cover `side` pixels.
fn blocks(side: usize, bits: usize) -> usize {
    side.div_ceil(1 << bits)
}

/// A stream while it is read.
struct Walk<'a> {
    bits: Bits<'a>,
    /// The bytes of the codes read so far.
    held: usize,
}

impl Walk<'_> {
    fn many(&mut self, n: usize) -> Read<usize> {
        let value = self.bits.many(n as u32).ok_or(DAMAGED)?;
        Ok(value as usize)
    }

    fn flag(&mut self) -> Read<bool> {
        Ok(self.many(1)? == 1)
    }

    fn symbol(&mut self, code: &Code) -> Read<usize> {
        let symbol = code.read(&mut self.bits).ok_or(DAMAGED)?;
        Ok(usize::from(symbol))
    }

    /// Past the transforms: the width of the picture as it is packed (a picture of few colours has several pixels in one).
    fn transforms(&mut self, mut width: usize, height: usize) -> Read<usize> {
        let mut seen = [false; 4];
        while self.flag()? {
            let kind = self.many(2)?;
            if std::mem::replace(&mut seen[kind], true) {
                return Err(DAMAGED);
            }
            match kind {
                // Green taken from red and blue: it has no data.
                2 => {}
                3 => {
                    let colours = self.many(8)? + 1;
                    self.image(colours, 1)?;
                    let packed = match colours {
                        ..=2 => 3,
                        3..=4 => 2,
                        5..=16 => 1,
                        _ => 0,
                    };
                    width = blocks(width, packed);
                }
                // The predictors and the change of colours: one pixel for each block.
                _ => {
                    let side = self.many(3)? + 2;
                    self.image(blocks(width, side), blocks(height, side))?;
                }
            }
        }
        Ok(width)
    }

    /// The colours the cache adds to the green code.
    fn cache(&mut self) -> Read<usize> {
        if !self.flag()? {
            return Ok(0);
        }
        match self.many(4)? {
            bits @ 1..=11 => Ok(1 << bits),
            _ => Err(DAMAGED),
        }
    }

    /// The lengths of the five codes of a group, whose tables are counted.
    fn group(&mut self, cache: usize) -> Read<[Vec<u8>; 5]> {
        let mut group: [Vec<u8>; 5] = Default::default();
        for (i, (lengths, symbols)) in group.iter_mut().zip(SYMBOLS).enumerate() {
            *lengths = self.lengths(symbols + if i == 0 { cache } else { 0 })?;
            self.held += table(lengths);
            if self.held > MOST {
                return Err(TOO_MANY);
            }
        }
        Ok(group)
    }

    /// The length of the code of each of `symbols` symbols, 0 for one that is not used.
    fn lengths(&mut self, symbols: usize) -> Read<Vec<u8>> {
        let mut lengths = vec![0; symbols];
        if self.flag()? {
            let two = self.flag()?;
            let wide = self.many(1)?;
            *lengths.get_mut(self.many(1 + 7 * wide)?).ok_or(DAMAGED)? = 1;
            if two {
                let second = lengths.get_mut(self.many(8)?).ok_or(DAMAGED)?;
                // The same symbol twice: the decoder reads a bit for it, where the specification has none.
                if std::mem::replace(second, 1) == 1 {
                    return Err(DAMAGED);
                }
            }
            return Ok(lengths);
        }
        let mut heads = [0; 19];
        for &slot in ORDER.iter().take(4 + self.many(4)?) {
            heads[slot] = self.many(3)? as u8;
        }
        let coder = Code::new(&heads).ok_or(DAMAGED)?;
        let most = if self.flag()? {
            let wide = 2 + 2 * self.many(3)?;
            2 + self.many(wide)?
        } else {
            symbols
        };
        self.unpack(&coder, most, &mut lengths)?;
        Ok(lengths)
    }

    /// `lengths` as `coder` packs them, in at most `most` steps: a length, the last one again, or a run of zeros.
    fn unpack(&mut self, coder: &Code, most: usize, lengths: &mut [u8]) -> Read<()> {
        if most > lengths.len() {
            return Err(DAMAGED);
        }
        let (mut at, mut last) = (0, 8);
        for _ in 0..most {
            if at == lengths.len() {
                break;
            }
            let (length, times) = match self.symbol(coder)? {
                16 => (last, 3 + self.many(2)?),
                17 => (0, 3 + self.many(3)?),
                18 => (0, 11 + self.many(7)?),
                length => (length as u8, 1),
            };
            if length > 0 {
                last = length;
            }
            let run = lengths.get_mut(at..at + times).ok_or(DAMAGED)?;
            run.fill(length);
            at += times;
        }
        Ok(())
    }

    /// Past a picture inside the stream: one more than the largest number its pixels have in red and green, which is how many groups it asks for
    /// when it gives the blocks their groups. A copy and a colour of the cache repeat a pixel that was counted (or 0).
    fn image(&mut self, width: usize, height: usize) -> Read<usize> {
        let cache = self.cache()?;
        let group = self.group(cache)?;
        let mut codes = Vec::new();
        for lengths in &group {
            codes.push(Code::new(lengths).ok_or(DAMAGED)?);
        }
        let (mut left, mut groups) = (width * height, 1);
        while left > 0 {
            let green = self.symbol(&codes[0])?;
            let run = match green {
                0..=255 => {
                    let red = self.symbol(&codes[1])?;
                    self.symbol(&codes[2])?;
                    self.symbol(&codes[3])?;
                    groups = groups.max(red * 256 + green + 1);
                    1
                }
                256..=279 => {
                    let run = self.distance(green - 256)?;
                    let from = self.symbol(&codes[4])?;
                    self.distance(from)?;
                    run
                }
                _ => 1,
            };
            left = left.checked_sub(run).ok_or(DAMAGED)?;
        }
        Ok(groups)
    }

    /// A length or a distance of a copy, from its symbol and the bits after it.
    fn distance(&mut self, symbol: usize) -> Read<usize> {
        if symbol < 4 {
            return Ok(symbol + 1);
        }
        let extra = (symbol - 2) >> 1;
        Ok(((2 + (symbol & 1)) << extra) + self.many(extra)? + 1)
    }
}

#[cfg(test)]
#[path = "stream_tests.rs"]
mod tests;

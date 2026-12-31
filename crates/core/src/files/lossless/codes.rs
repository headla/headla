//! One code of a lossless WebP by the lengths of its symbols (issue #1083): how it is read, and the memory its tables take in the decoder
//! (`image-webp` 0.2.5), which Headla's own reader (the module above) does not build.

use super::super::inflate::{Bits, Huffman};

/// What the decoder holds for a code beside its tables: the value itself (56 bytes, twice while the list of groups grows) and the heads of two
/// pieces of memory.
const CODE: usize = 144;

/// The bits a first table is indexed by; a longer code has its rest in a second table.
const FIRST_BITS: u8 = 10;

/// The longest code.
const LONGEST: u8 = 15;

/// The bytes of the code of these lengths: a first table for the longest code of at most ten bits, and a second table for every first ten bits
/// that longer codes share, as long as the longest of them asks for. (The list of second tables may hold twice what it needs.)
pub fn table(lengths: &[u8]) -> usize {
    let mut long: Vec<u8> = lengths.iter().copied().filter(|l| *l > 0).collect();
    if long.len() == 1 {
        return CODE;
    }
    long.sort_unstable();
    let first = 1usize << long.last().map_or(0, |l| *l.min(&FIRST_BITS));
    let whole = 1u32 << (LONGEST - FIRST_BITS);
    let (mut second, mut room) = (0, whole);
    for l in long.into_iter().filter(|l| *l > FIRST_BITS) {
        room -= 1 << (LONGEST - l);
        if room == 0 {
            second += 1usize << (l - FIRST_BITS);
            room = whole;
        }
    }
    CODE + 2 * first + 4 * second
}

/// A code as it is read: the one symbol it has takes no bits.
pub enum Code {
    One(u16),
    More(Huffman),
}

impl Code {
    /// The code of these lengths; None when it has no symbol, or is not whole (the decoder refuses both).
    pub fn new(lengths: &[u8]) -> Option<Code> {
        let mut used = (0u16..).zip(lengths).filter(|(_, l)| **l > 0);
        let (first, _) = used.next()?;
        if used.next().is_none() {
            return Some(Code::One(first));
        }
        let taken: u32 = lengths
            .iter()
            .filter(|l| **l > 0)
            .map(|l| 1 << (LONGEST - l))
            .sum();
        (taken == 1 << LONGEST).then_some(())?;
        Huffman::new(lengths).map(Code::More)
    }

    /// The next symbol; None when the bits end.
    pub fn read(&self, bits: &mut Bits) -> Option<u16> {
        match self {
            Code::One(symbol) => Some(*symbol),
            Code::More(code) => code.decode(bits),
        }
    }
}

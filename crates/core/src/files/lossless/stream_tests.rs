//! Tests of how the packed data of a lossless WebP is read, and of the memory of its code tables (issue #1083). A file of its own: the closest
//! tests, `inflate_tests.rs`, are of streams with another head. The numbers are those of the specification; the streams that no program writes
//! come from a writer of the testkit.

use super::*;
use headla_testkit::pictures::LOSSLESS_WEBPS;
use headla_testkit::webp_stream::{deep, grouped, Stream};

const ONE: usize = 144;
const TWO: usize = 148;

/// Five codes of one symbol.
fn plain(s: &mut Stream, green: usize) {
    s.one(green).one(0).one(0).one(0).one(0);
}

fn walk(s: &Stream) -> Walk<'_> {
    Walk {
        bits: Bits::new(&s.bytes),
        held: 0,
    }
}

#[test]
fn a_code_takes_a_first_table_and_a_second_for_each_ten_bits_that_longer_codes_share() {
    let bytes = |lengths: &[usize]| table(&lengths.iter().map(|l| *l as u8).collect::<Vec<_>>());
    assert_eq!(bytes(&[0, 7, 0]), ONE, "one symbol has no table");
    assert_eq!(bytes(&[1, 0, 1]), TWO);
    assert_eq!(bytes(&deep(10)), ONE + 2 * 1024);
    assert_eq!(bytes(&deep(11)), ONE + 2 * 1024 + 4 * 2);
    assert_eq!(bytes(&deep(15)), ONE + 2 * 1024 + 4 * 32);
    // Two second tables, of 2 and of 4 entries.
    let two: Vec<usize> = (1..=9).chain([12, 11, 11, 12, 11]).collect();
    assert_eq!(bytes(&two), ONE + 2 * 1024 + 4 * 6);
}

#[test]
fn a_code_that_is_empty_or_not_whole_is_refused() {
    assert!(Code::new(&[0, 0]).is_none());
    assert!(Code::new(&[2, 2, 2]).is_none());
    assert!(Code::new(&[1, 1, 1]).is_none());
    assert!(matches!(Code::new(&[0, 3]), Some(Code::One(1))));
    assert!(matches!(
        Code::new(&[15, 1, 15, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14]),
        Some(Code::More(_))
    ));
}

/// The width of the packed picture decides how many blocks the picture of the groups has: one bit for each, the last one names the second group.
#[test]
fn a_picture_of_few_colours_has_several_pixels_in_one() {
    for (colours, across) in [
        (2, 4),
        (3, 7),
        (4, 7),
        (5, 13),
        (16, 13),
        (17, 25),
        (256, 25),
    ] {
        let mut s = Stream::default();
        s.put(1, 1).put(3, 2).put(colours - 1, 8).put(0, 1);
        plain(&mut s, 0);
        // No more transforms, no cache, groups for blocks of 4 pixels, no cache in their picture.
        s.put(0, 2).put(1, 1).put(0, 3).put(0, 1);
        s.code(&[1, 1]).one(0).one(0).one(0).one(0);
        // 100 by 10 pixels: three rows of blocks.
        for _ in 1..across * 3 {
            s.put(0, 1);
        }
        s.put(1, 1);
        plain(&mut s, 0);
        s.code(&[1, 1]).one(0).one(0).one(0).one(0);
        let codes = 5 * ONE + (TWO + 4 * ONE) + 5 * ONE + (TWO + 4 * ONE);
        assert_eq!(tables(&s.bytes, (100, 10)), Ok(codes), "{colours} colours");
        s.bytes.truncate(s.bytes.len() - 2);
        assert_eq!(tables(&s.bytes, (100, 10)), Err(DAMAGED), "{colours}: cut");
    }
}

#[test]
fn a_transform_that_comes_twice_is_refused() {
    let mut s = Stream::default();
    s.put(1, 1).put(2, 2).put(0, 3);
    plain(&mut s, 0);
    assert_eq!(tables(&s.bytes, (9, 9)), Ok(5 * ONE));
    let mut s = Stream::default();
    s.put(1, 1).put(2, 2).put(1, 1).put(2, 2).put(0, 3);
    plain(&mut s, 0);
    assert_eq!(tables(&s.bytes, (9, 9)), Err(DAMAGED));
}

#[test]
fn a_cache_has_2_to_2048_colours() {
    let cache = |bits: usize| walk(Stream::default().put(1, 1).put(bits, 4)).cache();
    assert_eq!((cache(0), cache(1)), (Err(DAMAGED), Ok(2)));
    assert_eq!((cache(11), cache(12)), (Ok(2048), Err(DAMAGED)));
    assert_eq!(walk(Stream::default().put(0, 1)).cache(), Ok(0));
}

/// A picture in a stream with a cache of two colours: a pixel, the colour of the cache twice, a copy of four pixels, a pixel.
#[test]
fn copies_and_colours_of_the_cache_count_as_the_pixels_they_stand_for() {
    let mut s = Stream::default();
    s.put(1, 1).put(1, 4);
    // Green 1 is the code 0, green 259 (a copy of 4) is 10, green 281 (the second colour) is 11.
    let mut green = vec![0; 282];
    (green[1], green[259], green[281]) = (1, 2, 2);
    s.code(&green).one(2).one(0).one(0).one(0);
    s.put(0, 1).put(0b11, 2).put(0b11, 2).put(0b01, 2).put(0, 1);
    let mut read = walk(&s);
    assert_eq!(read.image(4, 2), Ok(2 * 256 + 1 + 1));
    assert_eq!(walk(&s).image(6, 1), Err(DAMAGED), "a copy past the end");
}

#[test]
fn the_length_of_a_copy_is_its_symbol_and_the_bits_after_it() {
    let run = |symbol, bits| walk(Stream::default().put(bits, 18)).distance(symbol);
    for (symbol, bits, length) in [
        (0, 0, 1),
        (3, 0, 4),
        (4, 1, 6),
        (5, 0, 7),
        (7, 0b110, 15),
        (23, 0, 3073),
        (39, 0, 786_433),
    ] {
        assert_eq!(run(symbol, bits), Ok(length), "symbol {symbol}");
    }
}

/// The start of a code whose lengths are packed by a code of these (symbol, length).
fn packed(s: &mut Stream, coder: &[(usize, usize)]) {
    s.put(0, 1).put(15, 4);
    for slot in ORDER {
        let length = coder.iter().find(|(symbol, _)| *symbol == slot);
        s.put(length.map_or(0, |(_, l)| *l), 3);
    }
}

#[test]
fn a_run_repeats_the_last_length_that_is_not_zero() {
    // The code: 3 is 0, "no code" is 10, "again" is 11. The lengths: 3, 0, 3 again six times, 3.
    let mut s = Stream::default();
    packed(&mut s, &[(3, 1), (0, 2), (16, 2)]);
    s.put(1, 1).put(1, 3).put(2, 4);
    s.put(0, 1).put(0b01, 2).put(0b11, 2).put(3, 2).put(0, 1);
    let mut lengths = vec![3, 0, 3, 3, 3, 3, 3, 3, 3];
    lengths.resize(40, 0);
    assert_eq!(walk(&s).lengths(40), Ok(lengths));
    // "Again" before any length repeats 8: 42 times six and once four are the 256 symbols.
    let mut s = Stream::default();
    packed(&mut s, &[(16, 1)]);
    s.put(0, 1);
    for _ in 0..42 {
        s.put(3, 2);
    }
    s.put(1, 2);
    assert_eq!(walk(&s).lengths(256), Ok(vec![8; 256]));
    assert_eq!(walk(&s).lengths(255), Err(DAMAGED), "a run past the end");
}

#[test]
fn lengths_for_more_symbols_than_there_are_and_a_symbol_named_twice_are_refused() {
    let mut s = Stream::default();
    s.code(&[1, 1, 0, 0]);
    assert_eq!(walk(&s).lengths(4), Ok(vec![1, 1, 0, 0]));
    assert_eq!(walk(&s).lengths(3), Err(DAMAGED));
    let two = |second: usize| {
        let mut s = Stream::default();
        s.put(0b111, 3).put(5, 8).put(second, 8);
        walk(&s).lengths(40)
    };
    assert!(two(6).is_ok_and(|l| l[5..7] == [1, 1] && l.len() == 40));
    assert_eq!((two(5), two(40)), (Err(DAMAGED), Err(DAMAGED)));
}

#[test]
fn the_tables_of_recorded_pictures_are_counted_to_the_byte() {
    for (i, (webp, at, bytes)) in LOSSLESS_WEBPS.into_iter().enumerate() {
        let (width, height) = crate::files::sniff(webp).unwrap().size.unwrap();
        let size = (width as usize, height as usize);
        assert_eq!(tables(&webp[at..], size), Ok(bytes), "picture {i}");
    }
}

#[test]
fn the_tables_may_take_32_million_bytes_and_not_one_code_more() {
    // The picture of the groups has five codes of one symbol; 20,000 groups have the rest.
    let stream = |last: &[usize]| {
        let mut s = grouped(20_000);
        for i in 0..20_000 * 5 {
            match i {
                0..8593 => s.code(&deep(10)),
                8593..8796 => s.code(&[1, 1]),
                99_999 => s.code(last),
                _ => s.one(0),
            };
        }
        s.bytes
    };
    let most = 5 * ONE + 8593 * (ONE + 2048) + 204 * TWO + (100_000 - 8593 - 204) * ONE;
    assert_eq!(most, 32_000_000);
    assert_eq!(tables(&stream(&[1, 1]), (10, 10)), Ok(most));
    assert_eq!(tables(&stream(&[2, 2, 2, 2]), (10, 10)), Err(TOO_MANY));
}

//! Tests of the folder comparison: equal folders, a changed pixel, a masked place, a missing file, a
//! different size and an empty folder. The PNG files are written here with stored zlib blocks.

use super::{compare_dirs, difference, mask_path, png::decode, png::Image, same_png};
use std::fs;
use std::path::{Path, PathBuf};

fn chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0, 0, 0, 0]);
    out
}

/// A PNG file of `w` x `h` RGBA pixels, every pixel `fill`, with the pixel at `dot` set to `mark`.
fn picture(
    w: usize,
    h: usize,
    fill: [u8; 4],
    dot: Option<(usize, usize)>,
    mark: [u8; 4],
) -> Vec<u8> {
    let mut raw = vec![];
    for y in 0..h {
        raw.push(0);
        for x in 0..w {
            raw.extend_from_slice(if dot == Some((x, y)) { &mark } else { &fill });
        }
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(60_000).collect();
    for (i, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(i + 1 == blocks.len()));
        zlib.extend((block.len() as u16).to_le_bytes());
        zlib.extend((!(block.len() as u16)).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let mut head = (w as u32).to_be_bytes().to_vec();
    head.extend((h as u32).to_be_bytes());
    head.extend([8, 6, 0, 0, 0]);
    let mut file = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    for part in [
        chunk(b"IHDR", &head),
        chunk(b"IDAT", &zlib),
        chunk(b"IEND", &[]),
    ] {
        file.extend(part);
    }
    file
}

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("compare-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    assert!(fs::create_dir_all(&dir).is_ok());
    dir
}

fn cleanup(dirs: &[&Path]) {
    for dir in dirs {
        let _ = fs::remove_dir_all(dir);
    }
}

fn put(dir: &Path, name: &str, bytes: &[u8]) {
    assert!(fs::write(dir.join(name), bytes).is_ok(), "{name}");
}

#[test]
fn a_picture_that_was_written_here_reads_back() {
    let image = decode(&picture(3, 2, [1, 2, 3, 255], Some((1, 1)), [9, 9, 9, 255])).unwrap();
    assert_eq!((image.width, image.height), (3, 2));
    assert_eq!(&image.rgba[16..20], &[9, 9, 9, 255]);
}

#[test]
fn equal_folders_have_no_differences() {
    let (a, b) = (folder("eq-a"), folder("eq-b"));
    for dir in [&a, &b] {
        put(
            dir,
            "home.png",
            &picture(8, 8, [255, 255, 255, 255], None, [0; 4]),
        );
        put(
            dir,
            "login.png",
            &picture(4, 4, [0, 0, 0, 255], Some((2, 2)), [5, 5, 5, 255]),
        );
    }
    assert_eq!(compare_dirs(&a, &b), Ok((vec![], 2)));
    cleanup(&[&a, &b]);
}

#[test]
fn one_changed_pixel_is_found_and_a_masked_one_is_not() {
    let (a, b) = (folder("px-a"), folder("px-b"));
    put(&a, "p.png", &picture(8, 8, [255; 4], None, [0; 4]));
    put(
        &b,
        "p.png",
        &picture(8, 8, [255; 4], Some((3, 4)), [0, 0, 0, 255]),
    );
    let (problems, n) = compare_dirs(&a, &b).unwrap();
    assert_eq!(n, 1);
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].starts_with("p.png: 1 pixels differ") && problems[0].contains("x 3..3, y 4..4"),
        "{problems:?}"
    );
    put(&a, "p.mask.json", b"[[2, 3, 3, 3]]");
    assert_eq!(mask_path(&a.join("p.png")), a.join("p.mask.json"));
    assert_eq!(
        compare_dirs(&a, &b),
        Ok((vec![], 1)),
        "the changed pixel is inside the mask"
    );
    put(&a, "p.mask.json", b"[[0, 0, 2, 2]]");
    assert_eq!(
        compare_dirs(&a, &b).unwrap().0.len(),
        1,
        "a mask elsewhere hides nothing"
    );
    // Issue #174: the same comparison of two pictures held in memory, as the login step holds its two captures.
    let (plain, dotted) = (
        picture(8, 8, [255; 4], None, [0; 4]),
        picture(8, 8, [255; 4], Some((3, 4)), [0, 0, 0, 255]),
    );
    assert_eq!(same_png(&plain, &plain), Ok(None));
    let found = same_png(&plain, &dotted)
        .unwrap_or_default()
        .unwrap_or_default();
    assert!(found.contains("x 3..3, y 4..4"), "{found}");
    assert!(same_png(&plain, b"not a picture").is_err());
    cleanup(&[&a, &b]);
}

#[test]
fn a_missing_file_and_a_different_size_are_differences() {
    let (a, b) = (folder("ms-a"), folder("ms-b"));
    put(&a, "same.png", &picture(4, 4, [1; 4], None, [0; 4]));
    put(&b, "same.png", &picture(4, 5, [1; 4], None, [0; 4]));
    put(&a, "only-a.png", &picture(2, 2, [1; 4], None, [0; 4]));
    put(&b, "only-b.png", &picture(2, 2, [1; 4], None, [0; 4]));
    let (problems, n) = compare_dirs(&a, &b).unwrap();
    assert_eq!(n, 1);
    assert_eq!(problems.len(), 3, "{problems:?}");
    assert!(problems
        .iter()
        .any(|p| p.starts_with("only-a.png: only in")));
    assert!(problems
        .iter()
        .any(|p| p.starts_with("only-b.png: only in")));
    assert!(problems
        .iter()
        .any(|p| p == "same.png: size 4x4 against 4x5"));
    cleanup(&[&a, &b]);
}

#[test]
fn an_empty_or_missing_folder_is_an_error_not_a_pass() {
    let (a, b) = (folder("em-a"), folder("em-b"));
    put(&a, "x.png", &picture(2, 2, [1; 4], None, [0; 4]));
    assert!(compare_dirs(&a, &b).is_err());
    assert!(compare_dirs(&a, &b.join("nowhere")).is_err());
    put(&b, "x.png", &picture(2, 2, [1; 4], None, [0; 4]));
    put(&b, "x.mask.json", b"not json");
    assert!(compare_dirs(&a, &b).unwrap_err().contains("mask"));
    put(&b, "x.mask.json", b"[[1, 2, 3]]");
    assert!(compare_dirs(&a, &b).is_err());
    cleanup(&[&a, &b]);
}

#[test]
fn the_share_of_changed_pixels_is_reported() {
    let a = Image {
        width: 2,
        height: 2,
        rgba: vec![0; 16],
    };
    let mut b = a.clone();
    b.rgba[0] = 1;
    assert_eq!(
        difference(&a, &b, &[]),
        Some("1 pixels differ (25.00 %), inside x 0..0, y 0..0".to_string())
    );
    assert_eq!(difference(&a, &a, &[]), None);
}

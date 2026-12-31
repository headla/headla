//! `headla-check --compare <dir> <dir>`: compare two folders of screenshots, picture by picture.
//!
//! A restructure must not change what the admin looks like, so the pictures of one build are held
//! against the pictures of another. The two folders must hold the same file names, the same sizes and
//! the same pixels. What is allowed to differ is masked: when a picture is taken, the places that show
//! something made fresh on every run (a date, a clock, "2 days ago", an id) are written next to it as
//! `<name>.mask.json`, a list of `[x, y, width, height]` rectangles in picture pixels, and a pixel
//! inside such a rectangle in either picture is not compared. The exit code is 0 for equal folders, 1 for a difference, 2 when a folder
//! cannot be read.

mod inflate;
mod png;

#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod inflate_tests;
#[cfg(test)]
mod png_tests;

/// A step that takes its own picture reads one pixel of it (issue #1220).
pub(crate) use png::decode;
use png::Image;
use std::fs;
use std::path::Path;

/// A masked place: x, y, width, height in picture pixels.
pub type Rect = [f64; 4];

/// The file that holds the masks of a picture: `home-light.png` has `home-light.mask.json`.
pub fn mask_path(picture: &Path) -> std::path::PathBuf {
    picture.with_extension("mask.json")
}

/// The masks written next to a picture (none when there is no file).
fn read_masks(picture: &Path) -> Result<Vec<Rect>, String> {
    let Ok(text) = fs::read_to_string(mask_path(picture)) else {
        return Ok(vec![]);
    };
    let list: Vec<Vec<f64>> =
        serde_json::from_str(&text).map_err(|e| format!("the mask file is not readable: {e}"))?;
    list.into_iter()
        .map(|r| <Rect>::try_from(r).map_err(|_| "a mask is not [x, y, width, height]".to_string()))
        .collect()
}

fn inside(masks: &[Rect], x: usize, y: usize) -> bool {
    let (x, y) = (x as f64, y as f64);
    masks
        .iter()
        .any(|m| x >= m[0] && x < m[0] + m[2] && y >= m[1] && y < m[1] + m[3])
}

/// What differs between two pictures outside the masks; None when they are equal.
pub fn difference(a: &Image, b: &Image, masks: &[Rect]) -> Option<String> {
    if (a.width, a.height) != (b.width, b.height) {
        return Some(format!(
            "size {}x{} against {}x{}",
            a.width, a.height, b.width, b.height
        ));
    }
    let (mut count, mut low, mut high) = (0usize, (usize::MAX, usize::MAX), (0usize, 0usize));
    for (i, (pa, pb)) in a.rgba.chunks(4).zip(b.rgba.chunks(4)).enumerate() {
        let (x, y) = (i % a.width, i / a.width);
        if pa != pb && !inside(masks, x, y) {
            count += 1;
            low = (low.0.min(x), low.1.min(y));
            high = (high.0.max(x), high.1.max(y));
        }
    }
    (count > 0).then(|| {
        let share = count as f64 * 100.0 / (a.width * a.height) as f64;
        format!(
            "{count} pixels differ ({share:.2} %), inside x {}..{}, y {}..{}",
            low.0, high.0, low.1, high.1
        )
    })
}

/// Two pictures held as PNG files in memory, with nothing masked (issue #174: two captures of one page in one run): what
/// differs, None when they are equal, or why a file could not be read.
pub fn same_png(a: &[u8], b: &[u8]) -> Result<Option<String>, String> {
    Ok(difference(&png::decode(a)?, &png::decode(b)?, &[]))
}

fn pictures(dir: &Path) -> Result<Vec<String>, String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("cannot read the folder {}: {e}", dir.display()))?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".png"))
        .collect();
    names.sort();
    Ok(names)
}

fn load(dir: &Path, name: &str) -> Result<(Image, Vec<Rect>), String> {
    let path = dir.join(name);
    let bytes = fs::read(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let image = png::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((image, read_masks(&path)?))
}

/// Compare the folders; the lines that say what differs (none: equal) and how many pictures were held
/// against each other. A folder without pictures is an error, so an empty folder never passes.
pub fn compare_dirs(a: &Path, b: &Path) -> Result<(Vec<String>, usize), String> {
    let (left, right) = (pictures(a)?, pictures(b)?);
    if left.is_empty() || right.is_empty() {
        return Err("a folder has no .png pictures to compare".into());
    }
    let mut problems = vec![];
    for name in left.iter().filter(|n| !right.contains(n)) {
        problems.push(format!("{name}: only in {}", a.display()));
    }
    for name in right.iter().filter(|n| !left.contains(n)) {
        problems.push(format!("{name}: only in {}", b.display()));
    }
    let both: Vec<&String> = left.iter().filter(|n| right.contains(n)).collect();
    for name in &both {
        let ((x, mx), (y, my)) = (load(a, name)?, load(b, name)?);
        let masks: Vec<Rect> = mx.into_iter().chain(my).collect();
        if let Some(what) = difference(&x, &y, &masks) {
            problems.push(format!("{name}: {what}"));
        }
    }
    Ok((problems, both.len()))
}

/// Run the comparison and say the result; the exit code.
pub fn run(a: &Path, b: &Path) -> i32 {
    match compare_dirs(a, b) {
        Err(e) => {
            eprintln!("{e}");
            2
        }
        Ok((problems, n)) if problems.is_empty() => {
            println!("{n} pictures are equal (masked places left out)");
            0
        }
        Ok((problems, n)) => {
            for p in &problems {
                eprintln!("{p}");
            }
            eprintln!("{} of {n} pictures differ or are missing", problems.len());
            1
        }
    }
}

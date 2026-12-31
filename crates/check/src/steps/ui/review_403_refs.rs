//! The reference pictures of the look review of issue #403, kept in the repository in `crates/check/look/review-403/pictures/`
//! (issue #520), which the `ui-review-403` step (`review_403.rs`) copies beside its own pictures in `shots/review-403/`. Each set
//! is made by `crates/check/look/review-403/make.sh`, which writes the checksums of the reference page it was made from last
//! (`made-from.txt`). Outside CI the step runs the script first when the kept page no longer matches them; in CI that is a
//! failure. A missing picture fails the step, named with that script, and is never a reason to make them again (issue #517).

use std::path::Path;

/// The script, kept in the repository, that makes the reference pictures.
pub(super) const MAKE: &str = "crates/check/look/review-403/make.sh";

/// The folder, kept in the repository, of the reference pictures that [`MAKE`] made (issue #520).
pub(super) const REFERENCES: &str = "crates/check/look/review-403/pictures";

/// The file of [`REFERENCES`] that `make.sh` writes last: the `cksum` line of each source of the page the pictures show.
const STAMP: &str = "made-from.txt";

/// The files of the reference page, in the order `make.sh` checks them; a change to any of them makes the pictures again.
const SOURCES: [(&str, &str); 5] = [
    ("app.jsx", include_str!("../../../look/review-403/app.jsx")),
    ("index.html", include_str!("../../../look/review-403/index.html")),
    ("run.mjs", include_str!("../../../look/review-403/run.mjs")),
    ("package.json", include_str!("../../../look/review-403/package.json")),
    ("package-lock.json", include_str!("../../../look/review-403/package-lock.json")),
];

/// The POSIX checksum of `data`, as `cksum` prints it: CRC-32 (polynomial 0x04C11DB7, high bit first) over the bytes and then
/// their length, inverted.
fn cksum(data: &[u8]) -> u32 {
    fn feed(crc: u32, byte: u8) -> u32 {
        (0..8).fold(crc ^ (u32::from(byte) << 24), |c, _| if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 })
    }
    let mut crc = data.iter().fold(0, |c, b| feed(c, *b));
    let mut len = data.len();
    while len > 0 {
        crc = feed(crc, (len & 0xff) as u8);
        len >>= 8;
    }
    !crc
}

/// What `make.sh` writes to [`STAMP`] for the page kept now: one `cksum` line per source.
fn stamp() -> String {
    SOURCES
        .iter()
        .map(|(name, text)| format!("{} {} {name}\n", cksum(text.as_bytes()), text.len()))
        .collect()
}

/// The pictures in `folder` were made from the reference page as it is kept now: `make.sh` finished there and checked the same
/// sources. A changed reference page, or a run of `make.sh` that stopped half way, makes them again.
pub(super) fn made(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join(STAMP)).is_ok_and(|seen| seen == stamp())
}

/// The reference pictures that are missing from `folder`, each named once, for the `(reference, width)` pairs given.
pub(super) fn missing(folder: &Path, wanted: &[(&str, u32)]) -> Vec<String> {
    let mut gone = Vec::new();
    for (reference, width) in wanted {
        let name = format!("mantine-{reference}-{width}.png");
        if !folder.join(&name).is_file() && !gone.contains(&name) {
            gone.push(name);
        }
    }
    gone
}

/// Put every wanted reference picture of `kept` into `out`, where the step saves the picture of the same control, so each picture
/// has its pair. A missing reference fails the step and is named with the script that makes it: a look review that compares
/// nothing never passes (issue #520).
pub(super) fn pair(kept: &Path, out: &Path, wanted: &[(&str, u32)]) -> Result<(), String> {
    let gone = missing(kept, wanted);
    if !gone.is_empty() {
        return Err(format!("no reference picture for {} in {}: make them with {MAKE}", gone.join(", "), kept.display()));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (reference, width) in wanted {
        let name = format!("mantine-{reference}-{width}.png");
        std::fs::copy(kept.join(&name), out.join(&name)).map_err(|e| format!("{name}: {e}"))?;
    }
    Ok(())
}

/// Every wanted reference picture is in `folder`, made from the kept page. Outside CI (`required`) the pictures are made with
/// `make` when they were not made from the kept page; in CI that is a failure. A missing picture then fails, with its name and
/// the script that makes it.
pub(super) fn ensure(
    folder: &Path,
    wanted: &[(&str, u32)],
    required: bool,
    make: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let failed = match (made(folder), required) {
        (true, _) => None,
        (false, true) => make().err().map(|e| format!("{MAKE} failed: {e}")),
        (false, false) => Some(format!("they show an older reference page: make them again with {MAKE}")),
    };
    let gone = missing(folder, wanted);
    match (failed, gone.is_empty()) {
        (None, true) => Ok(()),
        (Some(e), true) => Err(format!("the reference pictures in {}: {e}", folder.display())),
        (failed, false) => Err(format!(
            "no reference picture {} (make them with {MAKE}){}",
            gone.join(", "),
            failed.map_or_else(String::new, |e| format!("; {e}"))
        )),
    }
}

#[cfg(test)]
#[path = "review_403_refs_tests.rs"]
mod tests;

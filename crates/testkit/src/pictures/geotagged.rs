//! Photos as a phone writes them (issue #1515): the place, the time and the device stand beside the picture, in every block the formats have for them.
//! Each is made from a picture without them, so what Headla has to keep of it is known byte for byte and not worked out by Headla's own code.

use super::{extended_webp, HALVES_WEBP, SIDEWAYS_JPEG};
use headla_core::files::png::{chunk, encode_in, Image};

/// A photo: the file that is sent, and the file without its camera data.
#[derive(Debug)]
pub struct Geotagged {
    pub sent: Vec<u8>,
    pub kept: Vec<u8>,
}

const DEVICE: &[u8] = b"Headla Phone 7";
const TIME: &[u8] = b"2026:11:02 09:41:07";
/// 52 degrees, 31 minutes, 12 seconds: three fractions, as EXIF holds a latitude.
const LATITUDE: [u8; 24] = [
    52, 0, 0, 0, 1, 0, 0, 0, 31, 0, 0, 0, 1, 0, 0, 0, 12, 0, 0, 0, 1, 0, 0, 0,
];
const PLACE: &[u8] = b"exif:GPSLatitude=\"52,31.2N\"";

/// What a photo of this module says of its camera. None of it may be in a file that is kept.
pub const CAMERA_DATA: [&[u8]; 4] = [DEVICE, TIME, &LATITUDE, PLACE];

/// The EXIF block that says "turn right" (6) and nothing else, as Pillow wrote it in [`SIDEWAYS_JPEG`].
pub const TURN: &[u8] = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";

/// The EXIF block of a phone, the low byte first: the device, the turn (6), the time, and the place in a list of its own.
pub fn exif() -> Vec<u8> {
    let entry = |tag: u16, kind: u16, count: usize, value: u32| {
        let (tag, kind) = (tag.to_le_bytes(), kind.to_le_bytes());
        let (count, value) = ((count as u32).to_le_bytes(), value.to_le_bytes());
        [&tag[..], &kind, &count, &value].concat()
    };
    // The first list starts at byte 8 and takes 54, the second takes 30; what they point at follows.
    let (places, device) = (62, 92);
    let time = device + DEVICE.len() as u32;
    let latitude = time + TIME.len() as u32;
    let north = u32::from(b'N');
    [
        b"II*\0\x08\0\0\0\x04\0".to_vec(),
        entry(0x010F, 2, DEVICE.len(), device),
        entry(0x0112, 3, 1, 6),
        entry(0x0132, 2, TIME.len(), time),
        entry(0x8825, 4, 1, places),
        vec![0; 4],
        vec![2, 0],
        entry(1, 2, 2, north),
        entry(2, 5, 3, latitude),
        vec![0; 4],
        DEVICE.to_vec(),
        TIME.to_vec(),
        LATITUDE.to_vec(),
    ]
    .concat()
}

/// One segment of a JPEG.
pub fn segment(marker: u8, body: &[&[u8]]) -> Vec<u8> {
    let body = body.concat();
    let len = (body.len() as u16 + 2).to_be_bytes();
    [&[0xFF, marker], &len[..], &body].concat()
}

/// [`SIDEWAYS_JPEG`] as a phone would have sent it: its EXIF block in full, XMP, the device's own blocks, a comment, and a second picture with
/// data of its own after the end of the first.
pub fn jpeg() -> Geotagged {
    let blocks = [
        segment(0xE1, &[b"Exif\0\0", &exif()]),
        segment(0xE1, &[b"http://ns.adobe.com/xap/1.0/\0", PLACE]),
        segment(0xE2, &[b"MPF\0", DEVICE]),
        segment(0xED, &[b"Photoshop 3.0\0", PLACE]),
        segment(0xFE, &[DEVICE]),
    ];
    // The JFIF block of the recorded picture ends at byte 20, and its EXIF block at 56.
    let (head, rest) = (&SIDEWAYS_JPEG[..20], &SIDEWAYS_JPEG[56..]);
    let second = [&[0xFF, 0xD8][..], &blocks.concat(), &[0xFF, 0xD9]].concat();
    Geotagged {
        sent: [head, &blocks.concat(), rest, &second].concat(),
        kept: SIDEWAYS_JPEG.to_vec(),
    }
}

/// The colour profile of [`SIDEWAYS_JPEG`]: its block starts at byte 56 with 18 bytes before the profile.
pub fn profile() -> &'static [u8] {
    &SIDEWAYS_JPEG[74..662]
}

/// A PNG with a colour profile, the EXIF block, texts, a time, a block of the device's own, and bytes after its end.
pub fn png() -> Geotagged {
    let picture = Image {
        width: 2,
        height: 1,
        rgba: vec![220, 40, 40, 255, 40, 60, 220, 90],
    };
    let plain = encode_in(&picture, Some(profile()));
    let blocks = |parts: &[(&[u8; 4], &[u8])]| {
        let mut out = vec![];
        for (kind, body) in parts {
            chunk(&mut out, kind, body);
        }
        out
    };
    let camera = blocks(&[
        (b"tEXt", DEVICE),
        (b"eXIf", &exif()),
        (b"iTXt", PLACE),
        (b"zTXt", TIME),
        (b"tIME", &[7, 234, 11, 2, 9, 41, 7]),
        (b"phNe", DEVICE),
    ]);
    // The head of a PNG ends at byte 33. The checksum of the block that is left was worked out by another program (zlib of Python).
    let turn = [&26u32.to_be_bytes()[..], b"eXIf", TURN, &TURN_SUM].concat();
    let (head, rest) = plain.split_at(33);
    Geotagged {
        sent: [head, &camera, rest, &camera].concat(),
        kept: [head, &turn, rest].concat(),
    }
}

/// The checksum of the `eXIf` chunk that holds [`TURN`].
const TURN_SUM: [u8; 4] = 0xD667_4B69u32.to_be_bytes();

/// A lossy WebP with a colour profile, its EXIF block, XMP and a block of the device's own. The flags of its head name the first three.
pub fn webp() -> Geotagged {
    let (size, frame) = ((640, 400), &HALVES_WEBP[20..]);
    let exif = exif();
    Geotagged {
        sent: extended_webp(
            0x2C,
            size,
            &[
                (b"ICCP", profile()),
                (b"VP8 ", frame),
                (b"EXIF", &exif),
                (b"XMP ", PLACE),
                (b"phNe", DEVICE),
            ],
        ),
        kept: extended_webp(
            0x28,
            size,
            &[(b"ICCP", profile()), (b"VP8 ", frame), (b"EXIF", TURN)],
        ),
    }
}

/// The three photos with the type of each.
pub fn all() -> [(&'static str, Geotagged); 3] {
    [
        ("image/jpeg", jpeg()),
        ("image/png", png()),
        ("image/webp", webp()),
    ]
}

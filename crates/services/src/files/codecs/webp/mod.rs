//! `format=webp`: read (lossy or lossless) and written (lossless: the codec writes no lossy WebP, so `quality` is not used) by the `image`
//! crate. It is what `format=auto` answers to a browser that names `image/webp` in its `Accept` header, for a picture
//! kept without loss (`super::pair`) that a WebP can hold. The decoder gets a file only after `frames` has checked the sizes in it and
//! the memory its code tables take.

mod camera;
mod frames;

use super::{profile_with, read_with, write_with, Image};
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageFormat};

/// The most pixels along a side of a WebP.
const MOST_SIDE: u32 = 16_384;

headla_core::registry_entry! {
    /// The format.
    Webp: "webp", order 30
}

impl super::PictureCodec for Webp {
    fn media_type(&self) -> &'static str {
        "image/webp"
    }

    fn for_auto(&self, (width, height): (u32, u32)) -> bool {
        width.max(height) <= MOST_SIDE
    }

    fn decode(&self, bytes: &[u8]) -> Result<Image, String> {
        read_with(frames::fit(frames::sound(bytes)?)?, ImageFormat::WebP)
    }

    /// Written without loss, a photo takes 1 to 2 bytes a pixel.
    fn likely(&self, pixels: u64, _quality: Option<u8>) -> u64 {
        pixels * 3 / 2
    }

    fn moves(&self, head: &[u8]) -> bool {
        frames::moves(head)
    }

    fn profile(&self, bytes: &[u8]) -> Option<Vec<u8>> {
        profile_with(frames::sound(bytes).ok()?, ImageFormat::WebP)
    }

    fn without_camera_data(&self, bytes: Vec<u8>) -> Vec<u8> {
        camera::without(bytes)
    }

    fn encode(
        &self,
        img: &Image,
        profile: Option<&[u8]>,
        _quality: Option<u8>,
    ) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let (encoder, size) = (WebPEncoder::new_lossless(&mut out), (img.width, img.height));
        write_with(encoder, &img.rgba, size, ExtendedColorType::Rgba8, profile)?;
        Ok(out)
    }
}

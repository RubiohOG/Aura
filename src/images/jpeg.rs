//! Decode opaque JPEG covers into the buffer that will be uploaded. The regular
//! loader keeps RGB, a converted RGBA copy and the final pixels alive at once.
use std::collections::HashMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use egui::load::{BytesPoll, ImageLoadResult, ImageLoader, ImagePoll, LoadError, SizeHint};
use egui::{Color32, ColorImage};
use image::{ColorType, ImageDecoder, ImageFormat, ImageReader, metadata::Orientation};

/// Leave rotated pictures, unusual formats and errors to the original loader.
fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Jpeg)
        .into_decoder()
        .ok()?;
    if decoder.color_type() != ColorType::Rgb8 || decoder.orientation().ok()? != Orientation::NoTransforms {
        return None;
    }
    let (w, h) = decoder.dimensions();
    let count = u64::from(w) * u64::from(h);
    image::Limits::default().reserve(count.checked_mul(4)?).ok()?;
    let mut image = ColorImage::filled([w as usize, h as usize], Color32::TRANSPARENT);
    let pixels = image.as_raw_mut();
    let n = count as usize;
    decoder.read_image(&mut pixels[..3 * n]).ok()?;
    // Grow RGB into RGBA from the end, reading each triple before overwriting it.
    for i in (0..n).rev() {
        let j = 3 * i;
        let rgba = [pixels[j], pixels[j + 1], pixels[j + 2], 255];
        pixels[4 * i..4 * i + 4].copy_from_slice(&rgba);
    }
    Some(image)
}

struct Job {
    result: Arc<OnceLock<ImageLoadResult>>,
    last_draw: Instant,
}

#[derive(Default)]
pub struct Covers {
    jobs: Mutex<HashMap<String, Job>>,
}

impl ImageLoader for Covers {
    fn id(&self) -> &str {
        egui::generate_loader_id!(Covers)
    }

    fn load(&self, ctx: &egui::Context, uri: &str, _: SizeHint) -> ImageLoadResult {
        if !super::is_http(uri) && !uri.starts_with(super::FILE_COVER) {
            return Err(LoadError::NotSupported);
        }
        let pending = Ok(ImagePoll::Pending { size: None });
        if let Some(job) = self.jobs.lock().unwrap().get_mut(uri) {
            job.last_draw = Instant::now();
            return job.result.get().cloned().unwrap_or(pending);
        }
        let bytes = match ctx.try_load_bytes(uri)? {
            BytesPoll::Pending { size } => return Ok(ImagePoll::Pending { size }),
            BytesPoll::Ready { bytes, mime, .. }
                if bytes.starts_with(&[0xff, 0xd8, 0xff])
                    && mime
                        .as_deref()
                        .is_none_or(|m| matches!(m, "image/jpeg" | "image/jpg" | "application/octet-stream")) =>
            {
                bytes
            }
            _ => return Err(LoadError::NotSupported),
        };
        let job = Job {
            result: Arc::default(),
            last_draw: Instant::now(),
        };
        let target = Arc::downgrade(&job.result);
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("cover-jpeg".into())
            .spawn(move || {
                let image = decode(&bytes);
                // Forgetting a URI cancels its request, even if it is requested again.
                if let Some(result) = target.upgrade() {
                    let _ = result.set(
                        image
                            .map(|img| ImagePoll::Ready { image: Arc::new(img) })
                            .ok_or(LoadError::NotSupported),
                    );
                    ctx.request_repaint();
                }
            })
            .map_err(|_| LoadError::NotSupported)?;
        self.jobs.lock().unwrap().insert(uri.to_owned(), job);
        pending
    }

    fn forget(&self, uri: &str) {
        self.jobs.lock().unwrap().remove(uri);
    }

    fn forget_all(&self) {
        self.jobs.lock().unwrap().clear();
    }

    fn end_pass(&self, _: u64) {
        // The texture loader normally forgets a picture on upload. A row can
        // scroll out of view during decoding and never ask for the result.
        self.jobs
            .lock()
            .unwrap()
            .retain(|_, job| job.last_draw.elapsed() < Duration::from_secs(5));
    }

    fn has_pending(&self) -> bool {
        self.jobs.lock().unwrap().values().any(|job| job.result.get().is_none())
    }

    fn byte_size(&self) -> usize {
        self.jobs
            .lock()
            .unwrap()
            .values()
            .map(|job| match job.result.get() {
                Some(Ok(ImagePoll::Ready { image })) => std::mem::size_of_val(image.pixels.as_slice()),
                _ => 0,
            })
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ExtendedColorType, ImageEncoder, codecs::jpeg::JpegEncoder};

    fn jpeg(w: u32, h: u32, rotated: bool) -> Vec<u8> {
        let mut bytes = vec![];
        let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 91);
        if rotated {
            // TIFF with EXIF orientation 6 (clockwise quarter turn).
            encoder
                .set_exif_metadata(vec![
                    b'I', b'I', 42, 0, 8, 0, 0, 0, 1, 0, 0x12, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
                ])
                .unwrap();
        }
        let rgb: Vec<u8> = (0..w * h * 3).map(|k| (k * 73 + k / 3) as u8).collect();
        encoder.encode(&rgb, w, h, ExtendedColorType::Rgb8).unwrap();
        bytes
    }

    #[test]
    fn in_place_expansion_matches_the_original_pixels() {
        for (w, h) in [(1, 1), (2, 1), (3, 7), (127, 95), (544, 544), (1024, 1024)] {
            let bytes = jpeg(w, h, false);
            let reference = egui_extras::image::load_image_bytes(&bytes).unwrap();
            let image = decode(&bytes).unwrap();
            assert_eq!(image.size, reference.size);
            assert_eq!(image.source_size, reference.source_size);
            assert!(image.pixels == reference.pixels, "{w} x {h}");
        }
    }

    #[test]
    fn rotated_grayscale_and_invalid_pictures_take_the_regular_path() {
        let rotated = jpeg(17, 9, true);
        assert!(decode(&rotated).is_none());
        assert_eq!(egui_extras::image::load_image_bytes(&rotated).unwrap().size, [9, 17]);
        let mut gray = vec![];
        JpegEncoder::new(&mut gray).encode(&[24; 16], 4, 4, ExtendedColorType::L8).unwrap();
        assert!(decode(&gray).is_none());
        assert!(decode(&[0xff, 0xd8, 0xff]).is_none());
    }

    #[test]
    fn stale_results_expire_without_evicting_recent_ones() {
        let loader = Covers::default();
        let now = Instant::now();
        for (key, last_draw) in [("gone", now - Duration::from_secs(6)), ("here", now)] {
            let image = Arc::new(ColorImage::filled([3, 2], Color32::BLUE));
            let result = Arc::new(OnceLock::from(Ok(ImagePoll::Ready { image })));
            loader.jobs.lock().unwrap().insert(key.into(), Job { result, last_draw });
        }
        assert_eq!(loader.byte_size(), 48);
        loader.end_pass(1);
        assert_eq!(loader.byte_size(), 24);
        loader.forget("here");
        assert_eq!(loader.byte_size(), 0);
    }
}

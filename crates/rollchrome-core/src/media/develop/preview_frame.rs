//! Develop preview frame encoding with display-pixel histogram header (QL-3c).

/// Magic bytes identifying a Develop preview frame with its histogram header (QL-3c).
pub const DEVELOP_FRAME_MAGIC: &[u8; 4] = b"RCD1";

/// Byte length of the Develop preview frame header: 4-byte magic + 4*256 u32 bins + 3 u32 counts.
pub const DEVELOP_FRAME_HEADER_LEN: usize = 4 + 4 * 256 * 4 + 12;

/// Encodes a Develop preview image with its display-pixel histogram prepended (QL-3c).
///
/// Decodes `image_bytes` (the exact bytes the screen will show) to RGBA8 so the histogram matches
/// what is on screen, counts it with [`crate::media::histogram::histogram`], and prepends the
/// 4112-byte `RCD1` header before the unchanged encoded image bytes.
pub fn encode_develop_frame(image_bytes: &[u8]) -> Result<Vec<u8>, phototools_core::error::Error> {
    let decoded = image::load_from_memory(image_bytes).map_err(|e| {
        phototools_core::error::Error::Internal(format!("failed to decode develop preview: {e}"))
    })?;
    let rgba = decoded.to_rgba8();
    let (w, h) = rgba.dimensions();
    let hist = crate::media::histogram::histogram(rgba.as_raw(), w, h)?;

    let mut out = Vec::with_capacity(DEVELOP_FRAME_HEADER_LEN + image_bytes.len());
    out.extend_from_slice(DEVELOP_FRAME_MAGIC);
    for channel in [&hist.red, &hist.green, &hist.blue, &hist.luminance] {
        for &bin in channel {
            out.extend_from_slice(&bin.to_be_bytes());
        }
    }
    out.extend_from_slice(&hist.pixels.to_be_bytes());
    out.extend_from_slice(&hist.highlight_clipped.to_be_bytes());
    out.extend_from_slice(&hist.shadow_clipped.to_be_bytes());
    out.extend_from_slice(image_bytes);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_test_jpeg(w: u32, h: u32) -> Vec<u8> {
        let img = image::RgbImage::from_fn(w, h, |x, y| {
            image::Rgb([((x * 7) % 256) as u8, ((y * 11) % 256) as u8, 128])
        });
        let mut cursor = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(img)
            .write_to(&mut cursor, image::ImageFormat::Jpeg)
            .expect("encode test JPEG");
        cursor.into_inner()
    }

    #[test]
    fn encode_develop_frame_round_trips_bins_and_preserves_image_bytes() {
        let jpeg = encode_test_jpeg(16, 12);
        let frame = encode_develop_frame(&jpeg).expect("encode_develop_frame");
        assert_eq!(&frame[..4], b"RCD1");
        assert_eq!(frame.len(), DEVELOP_FRAME_HEADER_LEN + jpeg.len());
        assert_eq!(&frame[DEVELOP_FRAME_HEADER_LEN..], jpeg.as_slice());

        let read_u32 = |offset: usize| -> u32 {
            u32::from_be_bytes([
                frame[offset],
                frame[offset + 1],
                frame[offset + 2],
                frame[offset + 3],
            ])
        };
        let pixels = read_u32(4100);
        assert_eq!(pixels, 16 * 12);

        for c in 0..4 {
            let mut sum = 0u32;
            for b in 0..256 {
                sum += read_u32(4 + (c * 256 + b) * 4);
            }
            assert_eq!(sum, pixels, "channel {c} bins must sum to pixels");
        }
    }

    #[test]
    fn encode_develop_frame_rejects_non_image_input_without_panicking() {
        let err = encode_develop_frame(b"not a jpeg at all");
        assert!(err.is_err());
    }

    #[test]
    #[ignore = "timing, run in release"]
    fn encode_develop_frame_2048px_timing_budget() {
        let jpeg = encode_test_jpeg(2048, 1365);
        // Warm up once, then time 5 runs and report avg.
        let _ = encode_develop_frame(&jpeg).expect("warm-up");
        let runs = 5;
        let start = std::time::Instant::now();
        for _ in 0..runs {
            let frame = encode_develop_frame(&jpeg).expect("encode");
            std::hint::black_box(frame);
        }
        let elapsed = start.elapsed();
        let avg_ms = elapsed.as_secs_f64() * 1000.0 / runs as f64;
        eprintln!("encode_develop_frame 2048x1365 avg: {avg_ms:.2} ms over {runs} runs");
    }
}

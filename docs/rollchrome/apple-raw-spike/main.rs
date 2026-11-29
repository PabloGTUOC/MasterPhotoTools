//! AR-0 spike: develop a RAW through Core Image's RAW engine (as Photomator, Preview and sips do)
//! and write an 8-bit sRGB PNG, or time a 32-bit linear ProPhoto render.
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{kCGColorSpaceLinearSRGB, kCGColorSpaceSRGB, CGColorSpace};
use objc2_core_image::{kCIFormatRGBA8, kCIFormatRGBAf, CIContext, CIRAWFilter};
use objc2_foundation::{NSString, NSURL};
use std::ptr::NonNull;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (raw, out, mode) = (&args[1], &args[2], args.get(3).map(String::as_str).unwrap_or("srgb8"));
    let t0 = Instant::now();
    unsafe {
        let url = NSURL::fileURLWithPath(&NSString::from_str(raw));
        let filter = CIRAWFilter::filterWithImageURL(&url).expect("Core Image cannot open this RAW");
        let image = filter.outputImage().expect("no output image");
        let extent = image.extent();
        let (w, h) = (extent.size.width as usize, extent.size.height as usize);
        let ctx = CIContext::new();
        let bounds = CGRect::new(CGPoint::new(extent.origin.x, extent.origin.y), CGSize::new(w as f64, h as f64));
        if mode == "srgb8" {
            let cs = CGColorSpace::with_name(Some(kCGColorSpaceSRGB)).unwrap();
            let mut buf = vec![0u8; w * h * 4];
            ctx.render_toBitmap_rowBytes_bounds_format_colorSpace(&image, NonNull::new(buf.as_mut_ptr().cast()).unwrap(), (w * 4) as isize, bounds, kCIFormatRGBA8, Some(&cs));
            let rgb: Vec<u8> = buf.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            let elapsed = t0.elapsed();
            image::save_buffer(out, &rgb, w as u32, h as u32, image::ExtendedColorType::Rgb8).unwrap();
            println!("{raw}: {w}x{h} srgb8 in {:.0} ms (render only)", elapsed.as_secs_f64() * 1000.0);
        } else {
            let cs = CGColorSpace::with_name(Some(kCGColorSpaceLinearSRGB)).unwrap();
            let mut buf = vec![0f32; w * h * 4];
            ctx.render_toBitmap_rowBytes_bounds_format_colorSpace(&image, NonNull::new(buf.as_mut_ptr().cast()).unwrap(), (w * 16) as isize, bounds, kCIFormatRGBAf, Some(&cs));
            let max = buf.iter().cloned().fold(0f32, f32::max);
            println!("{raw}: {w}x{h} linear f32 in {:.0} ms, max {max:.3}", t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
}

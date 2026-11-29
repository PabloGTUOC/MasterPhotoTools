//! Measures `render_apple_preview` (draft at 800 px and full at 1600 px) on RAW files (AR-2).
//!
//! ```sh
//! cargo run --release -p rollchrome-core --features apple-raw --example apple_preview_bench -- \
//!     ~/Desktop/Revelar/IN/P1100528.RW2 ~/Desktop/Revelar/IN/P1100556.RW2 ~/Desktop/Revelar/IN/P1100560.RW2
//! ```

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use std::path::Path;
    use std::time::Instant;

    use rollchrome_core::media::develop::apple::{render_apple_preview, AppleOptions};
    use rollchrome_core::media::develop::{PREVIEW_DRAFT_EDGE, PREVIEW_MAX_EDGE};

    let mut args = std::env::args().skip(1);
    let mut save_dir: Option<std::path::PathBuf> = None;
    let mut paths: Vec<String> = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--save" {
            let dir = args.next().ok_or("--save requires a directory")?;
            save_dir = Some(std::path::PathBuf::from(dir));
        } else {
            paths.push(arg);
        }
    }
    if paths.is_empty() {
        eprintln!("usage: apple_preview_bench [--save <dir>] <raw files...>");
        std::process::exit(2);
    }
    if let Some(ref dir) = save_dir {
        std::fs::create_dir_all(dir)?;
    }

    let opts = AppleOptions::default();
    for path_str in &paths {
        let bytes = std::fs::read(path_str)?;
        let name = Path::new(path_str)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(path_str);

        let mut draft_ms = Vec::with_capacity(5);
        let mut draft_dims = (0u32, 0u32);
        for _ in 0..5 {
            let t0 = Instant::now();
            let rendered = render_apple_preview(&bytes, &opts, PREVIEW_DRAFT_EDGE, true)?;
            draft_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            draft_dims = (rendered.width, rendered.height);
        }
        draft_ms.sort_by(|a, b| a.total_cmp(b));

        let mut full_ms = Vec::with_capacity(5);
        let mut full_dims = (0u32, 0u32);
        let mut full_bytes = Vec::new();
        for _ in 0..5 {
            let t0 = Instant::now();
            let rendered = render_apple_preview(&bytes, &opts, PREVIEW_MAX_EDGE, false)?;
            full_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
            full_dims = (rendered.width, rendered.height);
            full_bytes = rendered.bytes;
        }
        if let Some(ref dir) = save_dir {
            let stem = Path::new(path_str)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("preview");
            std::fs::write(dir.join(format!("{stem}-full.jpg")), &full_bytes)?;
        }
        full_ms.sort_by(|a, b| a.total_cmp(b));

        println!(
            "{name}: draft {}x{} median {:.1} ms (all: {:?}) | full {}x{} median {:.1} ms (all: {:?})",
            draft_dims.0,
            draft_dims.1,
            draft_ms[2],
            draft_ms.iter().map(|v| format!("{v:.1}")).collect::<Vec<_>>(),
            full_dims.0,
            full_dims.1,
            full_ms[2],
            full_ms.iter().map(|v| format!("{v:.1}")).collect::<Vec<_>>(),
        );
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("apple_preview_bench is macOS-only");
    std::process::exit(1);
}

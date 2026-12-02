//! Develops RAW files through Develop's own `develop_one` path using `NEUTRAL_LOOK`
//! (Apple's Core Image RAW engine on macOS with `apple-raw`), writing `<stem>.jpg` into
//! `<out dir>` and reporting total and per-photograph timings.
//!
//! ```sh
//! cargo run --release -p rollchrome-core --features apple-raw --example apple_neutral -- \
//!     <out dir> [--long-edge 1920] <raw files...>
//! ```

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Instant;

use phototools_core::error::Error;
use phototools_core::jobs::Progress;
use phototools_core::media::meta::ExifWriter;
use rollchrome_core::media::develop::{Look, OutputFormat};
use rollchrome_core::media::film::Grain;
use rollchrome_core::tools::develop::{
    execute_develop, plan_develop_with, DevelopItem, DevelopOutput, DevelopStore,
    DEFAULT_CAPTURE_SHARPENING, DEFAULT_LENS_CORRECTION, DEFAULT_NOISE_REDUCTION, NEUTRAL_LOOK,
};

struct NoopProgress;

impl Progress for NoopProgress {
    fn report(&self, _done: u64, _total: u64, _current: &str) {}
    fn cancelled(&self) -> bool {
        false
    }
}

struct ExampleStore {
    sources: HashMap<String, PathBuf>,
    out_dir: PathBuf,
    exif: Option<ExifWriter>,
}

impl DevelopStore for ExampleStore {
    fn existing_outputs(&self) -> Result<BTreeSet<String>, Error> {
        Ok(BTreeSet::new())
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, Error> {
        let path = self
            .sources
            .get(name)
            .ok_or_else(|| Error::Refused(format!("unknown source {name}")))?;
        Ok(std::fs::read(path)?)
    }

    fn look(&self, look: &str) -> Result<Look, Error> {
        Err(Error::Refused(format!(
            "example only develops neutral; unexpected look '{look}'"
        )))
    }

    fn create_new(&mut self, output: &str, bytes: &[u8]) -> Result<(), Error> {
        std::fs::write(self.out_dir.join(output), bytes)?;
        Ok(())
    }

    fn carry_metadata(
        &mut self,
        source: &str,
        output: &str,
        width: u32,
        height: u32,
        _format: OutputFormat,
    ) -> Result<(), Error> {
        let Some(writer) = self.exif.as_mut() else {
            return Ok(());
        };
        let Some(src) = self.sources.get(source) else {
            return Ok(());
        };
        let dst = self.out_dir.join(output);
        writer.copy_metadata_to_derivative(src, &dst, width, height, false)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let Some(out_arg) = args.next() else {
        eprintln!("usage: apple_neutral <out dir> [--long-edge N] <raw files...>");
        std::process::exit(2);
    };
    let out_dir = PathBuf::from(out_arg);
    std::fs::create_dir_all(&out_dir)?;

    let mut long_edge: Option<u32> = None;
    let mut apple_nr: Option<f32> = None;
    let mut apple_sharpness: Option<f32> = None;
    let mut raw_paths: Vec<PathBuf> = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--long-edge" {
            let val = args
                .next()
                .ok_or("--long-edge requires a pixel count")?
                .parse::<u32>()?;
            long_edge = Some(val);
        } else if let Some(val) = arg.strip_prefix("--long-edge=") {
            long_edge = Some(val.parse::<u32>()?);
        } else if arg == "--nr" {
            let val = args.next().ok_or("--nr requires a value")?.parse::<f32>()?;
            apple_nr = Some(val);
        } else if arg == "--sharpness" {
            let val = args
                .next()
                .ok_or("--sharpness requires a value")?
                .parse::<f32>()?;
            apple_sharpness = Some(val);
        } else {
            raw_paths.push(PathBuf::from(arg));
        }
    }

    if raw_paths.is_empty() {
        eprintln!("usage: apple_neutral <out dir> [--long-edge N] <raw files...>");
        std::process::exit(2);
    }

    let mut sources = HashMap::new();
    let mut items = Vec::with_capacity(raw_paths.len());
    for path in &raw_paths {
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| format!("invalid file name: {}", path.display()))?
            .to_string();
        sources.insert(name.clone(), path.clone());
        items.push(DevelopItem {
            name,
            look: Some(NEUTRAL_LOOK.to_string()),
            exposure_ev: 0.0,
            grain: Grain::Off,
            noise_reduction: DEFAULT_NOISE_REDUCTION,
            lens_correction: DEFAULT_LENS_CORRECTION,
            capture_sharpening: DEFAULT_CAPTURE_SHARPENING,
            apple_noise_reduction: apple_nr,
            apple_sharpness,
            ..Default::default()
        });
    }

    let output = DevelopOutput {
        also_tiff: false,
        long_edge,
        folder: Some(out_dir.display().to_string()),
    };
    let format = OutputFormat::Jpeg { quality: 95 };
    let plan = plan_develop_with(&items, format, &output, &BTreeSet::new());

    let mut store = ExampleStore {
        sources,
        out_dir: out_dir.clone(),
        exif: ExifWriter::start().ok(),
    };

    let t0 = Instant::now();
    let summary = execute_develop(plan, &mut store, &NoopProgress);
    let elapsed = t0.elapsed();

    for skip in &summary.skipped {
        eprintln!("skipped {}: {}", skip.file, skip.reason);
    }
    for fail in &summary.failures {
        eprintln!("failed {}: {}", fail.file, fail.reason);
    }
    for note in &summary.lens_skipped {
        eprintln!("note {}: {}", note.file, note.reason);
    }

    let count = summary.developed.len();
    let per_photo = if count > 0 {
        elapsed.as_secs_f64() / count as f64
    } else {
        0.0
    };
    println!(
        "developed {count} files into {} in {:.3}s ({:.3}s/photo)",
        out_dir.display(),
        elapsed.as_secs_f64(),
        per_photo
    );
    if !summary.failures.is_empty() {
        std::process::exit(1);
    }
    Ok(())
}

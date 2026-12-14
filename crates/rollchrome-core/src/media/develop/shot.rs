//! Photograph metadata for Develop's stage caption (QL-3c).
//!
//! Reads the RAW file's EXIF in-process via `rawler` (G3 forbids invoking `exiftool` for reads).

use rawler::decoders::RawDecodeParams;
use rawler::rawsource::RawSource;

/// Camera, ISO, shutter speed and focal length read from a RAW file.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ShotInfo {
    pub camera: Option<String>,
    pub iso: Option<u32>,
    pub exposure_s: Option<f32>,
    pub focal_mm: Option<f32>,
}

/// Reads `ShotInfo` from a RAW file's metadata via `rawler`.
pub fn shot_info(raw: &[u8]) -> Option<ShotInfo> {
    let source = RawSource::new_from_shared_vec(std::sync::Arc::new(raw.to_vec()));
    let decoder = rawler::get_decoder(&source).ok()?;
    let md = decoder
        .raw_metadata(&source, &RawDecodeParams::default())
        .ok()?;

    let camera = format_camera(&md.make, &md.model);
    let iso = md
        .exif
        .iso_speed_ratings
        .map(u32::from)
        .filter(|&v| v > 0)
        .or_else(|| md.exif.iso_speed.filter(|&v| v > 0))
        .or_else(|| md.exif.recommended_exposure_index.filter(|&v| v > 0));

    let rational = |r: &rawler::formats::tiff::Rational| {
        if r.d == 0 {
            return None;
        }
        let val = r.n as f32 / r.d as f32;
        (val.is_finite() && val > 0.0).then_some(val)
    };

    let exposure_s = md.exif.exposure_time.as_ref().and_then(rational);
    let focal_mm = md.exif.focal_length.as_ref().and_then(rational);

    Some(ShotInfo {
        camera,
        iso,
        exposure_s,
        focal_mm,
    })
}

fn format_camera(make: &str, model: &str) -> Option<String> {
    let make = make.trim();
    let model = model.trim();
    match (make.is_empty(), model.is_empty()) {
        (true, true) => None,
        (true, false) => Some(model.to_string()),
        (false, true) => Some(make.to_string()),
        (false, false) => {
            if model.to_lowercase().starts_with(&make.to_lowercase()) {
                Some(model.to_string())
            } else {
                Some(format!("{make} {model}"))
            }
        }
    }
}

fn format_one_decimal(v: f32) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").unwrap_or(&s).to_string()
}

impl ShotInfo {
    /// Formats the present parts as `camera · ISO · shutter · focal length`, or `None` if all are absent.
    pub fn caption(&self) -> Option<String> {
        let mut parts: Vec<String> = Vec::with_capacity(4);
        if let Some(camera) = self
            .camera
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            parts.push(camera.to_string());
        }
        if let Some(iso) = self.iso.filter(|&v| v > 0) {
            parts.push(format!("ISO {iso}"));
        }
        if let Some(t) = self.exposure_s.filter(|&v| v.is_finite() && v > 0.0) {
            if t < 1.0 {
                let denom = (1.0 / t).round().max(1.0) as u32;
                parts.push(format!("1/{denom} s"));
            } else {
                parts.push(format!("{} s", format_one_decimal(t)));
            }
        }
        if let Some(f) = self.focal_mm.filter(|&v| v.is_finite() && v > 0.0) {
            parts.push(format!("{} mm", format_one_decimal(f)));
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join(" · "))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_name_does_not_repeat_make_when_model_starts_with_it() {
        assert_eq!(
            format_camera("Canon", "Canon EOS R5"),
            Some("Canon EOS R5".to_string())
        );
        assert_eq!(
            format_camera("canon", "Canon EOS R5"),
            Some("Canon EOS R5".to_string())
        );
        assert_eq!(
            format_camera("Panasonic", "DMC-LX100"),
            Some("Panasonic DMC-LX100".to_string())
        );
        assert_eq!(format_camera("  ", "  "), None);
    }

    #[test]
    fn shutter_formats_fractions_under_one_second_and_decimals_from_one_second() {
        let fmt = |t: f32| {
            ShotInfo {
                exposure_s: Some(t),
                ..Default::default()
            }
            .caption()
        };
        assert_eq!(fmt(1.0 / 250.0), Some("1/250 s".to_string()));
        assert_eq!(fmt(1.0 / 8.0), Some("1/8 s".to_string()));
        assert_eq!(fmt(1.0 / 3.0), Some("1/3 s".to_string()));
        assert_eq!(fmt(1.0), Some("1 s".to_string()));
        assert_eq!(fmt(1.3), Some("1.3 s".to_string()));
        assert_eq!(fmt(30.0), Some("30 s".to_string()));
    }

    #[test]
    fn focal_length_drops_trailing_point_zero_and_keeps_tenths() {
        let fmt = |f: f32| {
            ShotInfo {
                focal_mm: Some(f),
                ..Default::default()
            }
            .caption()
        };
        assert_eq!(fmt(24.0), Some("24 mm".to_string()));
        assert_eq!(fmt(10.9), Some("10.9 mm".to_string()));
    }

    #[test]
    fn caption_joins_present_parts_when_middle_parts_are_missing() {
        let info = ShotInfo {
            camera: Some("Panasonic DMC-LX100".to_string()),
            iso: None,
            exposure_s: None,
            focal_mm: Some(10.9),
        };
        assert_eq!(
            info.caption(),
            Some("Panasonic DMC-LX100 · 10.9 mm".to_string())
        );
    }

    #[test]
    fn caption_returns_none_when_all_parts_are_missing() {
        assert_eq!(ShotInfo::default().caption(), None);
    }
}

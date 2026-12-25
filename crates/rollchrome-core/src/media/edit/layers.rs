//! Compiled mask layers and shared per-stage evaluation (ML-2).
//!
//! ### Why layers blend per stage rather than rendering a second frame
//! A mask layer acts **on top of** the global result inside its coverage (plan decision 1:
//! `c ← c + w × (L(c) − c)`), with masks stacking in list order. Blending at each global stage's
//! own position keeps every tool in its natural colour space — HSL/hue/B&W/point colour, vignette
//! and looks in scene-linear light; curves, colour grading, 3D LUT and film grain in display sRGB
//! — without allocating a second full-resolution frame per mask or running display-space tools
//! before linear-light tools.
//!
//! Both the export pipeline (`pipeline.rs`) and the preview pipeline (`preview.rs`) call the exact
//! same `CompiledLayer` methods below so they cannot drift apart on arithmetic. Masks whose layer
//! is at rest (`MaskLayer::is_identity()`) never compile a `CompiledLayer` and take today's
//! unlayered code path unchanged.
//!
//! ### Why the grain seed includes the mask id
//! Global grain is seeded from `source_sha256`. A mask layer's grain is compiled with
//! `format!("{source_sha256}:{mask_id}")` so that local grain does not repeat or constructively
//! lock onto the global grain pattern (or another mask's grain pattern) at the same pixels.

use super::curves::ToneCurvesTable;
use super::grading::CompiledGradingTable;
use super::grain::{CompiledGrain, RowGrainParams};
use super::hsl::CompiledHslTable;
use super::looks::{aces_narkowicz, LookEffects};
use super::lut::Lut;
use super::masks::{CompiledMasks, Mask, MaskLayer};
use super::pipeline::AdjustmentRecipe;
use super::point_colour::CompiledPointColours;
use super::vignette::CompiledVignette;
use crate::tools::lut_library::MaskLuts;
use phototools_core::error::Error;
use rayon::prelude::*;
use std::sync::Arc;

/// Lattice dimension of a per-mask baked display-colour table (33^3 = 35,937 entries) (ML-5).
pub const BAKED_DISPLAY_SIZE: usize = 33;

/// True when a mask layer has two or more of curves, grading and a 3D LUT active,
/// making a single baked 3D table faster than running the stages in sequence (ML-5).
///
/// A lone curve is cheaper than a 3D lookup, and a lone LUT is already one, so baking
/// a single tool would only add interpolation error.
#[inline]
pub fn layer_should_bake_display(layer: &MaskLayer) -> bool {
    let has_curves = layer.curves.as_ref().is_some_and(|c| !c.is_identity());
    let has_grading = layer.grading.as_ref().is_some_and(|g| !g.is_identity());
    let has_lut = layer.lut.is_some() && layer.lut_intensity > 0.0;
    (has_curves as u8) + (has_grading as u8) + (has_lut as u8) >= 2
}

/// Evaluates one mask layer's display-colour group (curves -> grading -> 3D LUT at intensity)
/// before blending by the mask weight. Shared by [`BakedDisplayColour::build`] and the exact
/// path in [`CompiledLayer::apply_display_colour`] so they cannot drift apart (ML-5).
#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub fn eval_display_colour(
    curves: Option<&ToneCurvesTable>,
    grading: Option<&CompiledGradingTable>,
    lut: Option<&Lut>,
    lut_intensity: f32,
    lut_is_unit: bool,
    r: f32,
    g: f32,
    b: f32,
) -> [f32; 3] {
    let (mut lr, mut lg, mut lb) = (r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0));
    if let Some(curves) = curves {
        (lr, lg, lb) = curves.apply(lr, lg, lb);
    }
    if let Some(grading) = grading {
        (lr, lg, lb) = CompiledGradingTable::apply_table(&grading.table, lr, lg, lb);
    }
    if let Some(lut) = lut {
        let lut_out = if lut_is_unit {
            lut.sample_unit([lr, lg, lb])
        } else {
            lut.sample([lr, lg, lb])
        };
        lr = (lr + lut_intensity * (lut_out[0] - lr)).clamp(0.0, 1.0);
        lg = (lg + lut_intensity * (lut_out[1] - lg)).clamp(0.0, 1.0);
        lb = (lb + lut_intensity * (lut_out[2] - lb)).clamp(0.0, 1.0);
    }
    [lr.clamp(0.0, 1.0), lg.clamp(0.0, 1.0), lb.clamp(0.0, 1.0)]
}

/// A mask layer's display-colour group (curves -> grading -> 3D LUT at intensity) baked
/// into a 33^3 RGB lattice with trilinear interpolation for fast interactive previews (ML-5).
///
/// Trilinear interpolation is used here rather than `Lut`'s tetrahedral sampler because
/// across the sharp C0 clamp crease in `CompiledGradingTable::apply_table` (where
/// `(r + delta).clamp(0, 1)` turns on along a diagonal), averaging all 8 cube corners keeps
/// worst-case error below 5/255 (4.83/255 vs 6.80/255 tetrahedral) while keeping the table
/// compact (~431 KiB) and fast to rebuild when dragging a slider. Export never uses this.
#[derive(Debug, Clone)]
pub struct BakedDisplayColour {
    size: usize,
    /// Lattice nodes in Red-fastest order: `index = r + g * size + b * size * size`.
    data: Vec<[f32; 3]>,
}

impl BakedDisplayColour {
    /// Builds a [`BAKED_DISPLAY_SIZE`]^3 baked table by evaluating [`eval_display_colour`]
    /// at every lattice point `i / (size - 1)`.
    pub fn build(
        curves: Option<&ToneCurvesTable>,
        grading: Option<&CompiledGradingTable>,
        lut: Option<&Lut>,
        lut_intensity: f32,
    ) -> Self {
        Self::build_with_size(BAKED_DISPLAY_SIZE, curves, grading, lut, lut_intensity)
    }

    /// Builds a `size`^3 baked table (exposed so tests can compare lattice sizes).
    pub fn build_with_size(
        size: usize,
        curves: Option<&ToneCurvesTable>,
        grading: Option<&CompiledGradingTable>,
        lut: Option<&Lut>,
        lut_intensity: f32,
    ) -> Self {
        assert!(size >= 2, "BakedDisplayColour size must be >= 2");
        let lut_is_unit = lut.is_some_and(|l| l.is_unit_domain());
        let inv_max = 1.0 / (size - 1) as f32;
        let plane = size * size;
        let mut data = vec![[0.0f32; 3]; size * plane];
        data.par_chunks_exact_mut(plane)
            .enumerate()
            .for_each(|(bi, b_slice)| {
                let b = bi as f32 * inv_max;
                for gi in 0..size {
                    let g = gi as f32 * inv_max;
                    let row_offset = gi * size;
                    for ri in 0..size {
                        let r = ri as f32 * inv_max;
                        b_slice[row_offset + ri] = eval_display_colour(
                            curves,
                            grading,
                            lut,
                            lut_intensity,
                            lut_is_unit,
                            r,
                            g,
                            b,
                        );
                    }
                }
            });
        Self { size, data }
    }

    /// Samples the baked table at display RGB in `[0, 1]` using trilinear interpolation.
    #[inline(always)]
    pub fn sample(&self, r: f32, g: f32, b: f32) -> [f32; 3] {
        let n = self.size;
        let n_minus_1 = (n - 1) as f32;
        let u = r.clamp(0.0, 1.0) * n_minus_1;
        let v = g.clamp(0.0, 1.0) * n_minus_1;
        let w = b.clamp(0.0, 1.0) * n_minus_1;

        let max_idx = n - 2;
        let i = (u as usize).min(max_idx);
        let j = (v as usize).min(max_idx);
        let k = (w as usize).min(max_idx);

        let dr = u - i as f32;
        let dg = v - j as f32;
        let db = w - k as f32;

        let n2 = n * n;
        let base = i + j * n + k * n2;
        // Invariant: base + 1 + n + n2 <= (n-1) + (n-1)*n + (n-1)*n^2 = n^3 - 1 < self.data.len().
        let get =
            |offset: usize| -> [f32; 3] { unsafe { *self.data.get_unchecked(base + offset) } };

        let c000 = get(0);
        let c100 = get(1);
        let c010 = get(n);
        let c110 = get(1 + n);
        let c001 = get(n2);
        let c101 = get(1 + n2);
        let c011 = get(n + n2);
        let c111 = get(1 + n + n2);

        let lerp = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] {
            [
                a[0] + t * (b[0] - a[0]),
                a[1] + t * (b[1] - a[1]),
                a[2] + t * (b[2] - a[2]),
            ]
        };

        let c00 = lerp(c000, c100, dr);
        let c10 = lerp(c010, c110, dr);
        let c01 = lerp(c001, c101, dr);
        let c11 = lerp(c011, c111, dr);

        let c0 = lerp(c00, c10, dg);
        let c1 = lerp(c01, c11, dg);

        lerp(c0, c1, db)
    }

    /// Lattice dimension per axis.
    pub fn size(&self) -> usize {
        self.size
    }
}

/// Optional callback supplying cached per-mask baked display tables during preview compilation.
pub type BakedDisplayProvider<'p> = &'p dyn Fn(&Mask) -> Option<Arc<BakedDisplayColour>>;

/// Validates that every enabled mask whose layer requests a LUT at `lut_intensity > 0.0`
/// has a matching LUT in `mask_luts` whose SHA-256 equals the recipe's `LutRef::sha256`.
///
/// Mirrors [`super::pipeline::validate_lut`]: a missing or mismatched mask LUT is refused
/// naming the mask and never silently skipped (ML-2, G10).
pub fn validate_mask_luts(recipe: &AdjustmentRecipe, mask_luts: &MaskLuts) -> Result<(), Error> {
    for mask in &recipe.masks {
        if !mask.enabled {
            continue;
        }
        let Some(lut_ref) = &mask.layer.lut else {
            continue;
        };
        if mask.layer.lut_intensity <= 0.0 {
            continue;
        }
        match mask_luts.get(&lut_ref.sha256) {
            Some(provided) => {
                if provided.sha256 != lut_ref.sha256 {
                    return Err(Error::Refused(format!(
                        "LUT sha256 mismatch for '{}' on mask '{}': recipe expected {}, but provided LUT has {}",
                        lut_ref.name, mask.name, lut_ref.sha256, provided.sha256
                    )));
                }
            }
            None => {
                return Err(Error::Refused(format!(
                    "mask '{}' requires 3D LUT '{}' ({}), but it was not provided",
                    mask.name, lut_ref.name, lut_ref.sha256
                )));
            }
        }
    }
    Ok(())
}

/// Linearly blends `below` toward `layer` by `w` in `[0, 1]`.
#[inline(always)]
fn blend_rgb(r: f32, g: f32, b: f32, lr: f32, lg: f32, lb: f32, w: f32) -> (f32, f32, f32) {
    if w >= 1.0 {
        (lr, lg, lb)
    } else {
        (r + w * (lr - r), g + w * (lg - g), b + w * (lb - b))
    }
}

/// One active mask's compiled layer tools, built once per render and called per pixel by both
/// export and preview.
pub struct CompiledLayer<'a> {
    /// Index of this mask inside `CompiledMasks::active_masks()`.
    pub mask_idx: usize,
    pub hsl: Option<CompiledHslTable>,
    pub points: Option<CompiledPointColours>,
    pub has_linear_colour: bool,
    pub vignette: Option<CompiledVignette>,
    pub looks: Option<LookEffects>,
    pub has_bloom: bool,
    pub has_tone_mapper: bool,
    pub curves: Option<ToneCurvesTable>,
    pub grading: Option<CompiledGradingTable>,
    pub lut: Option<&'a Lut>,
    pub lut_intensity: f32,
    pub lut_is_unit: bool,
    pub baked_display: Option<Arc<BakedDisplayColour>>,
    pub has_display_colour: bool,
    pub grain: Option<CompiledGrain>,
}

impl<'a> CompiledLayer<'a> {
    /// Compiles one non-identity `Mask`'s layer for a frame of `width × height`.
    ///
    /// Expects `validate_mask_luts` to have already succeeded for the recipe.
    pub fn compile(
        mask_idx: usize,
        mask: &Mask,
        mask_luts: &'a MaskLuts,
        width: u32,
        height: u32,
        source_sha256: &str,
        baked_provider: Option<BakedDisplayProvider<'_>>,
    ) -> Result<Self, Error> {
        let mask_id = &mask.id;
        let mask_name = &mask.name;
        let layer = &mask.layer;
        let compiled_hsl = CompiledHslTable::from_recipe_with_bw(
            layer.hsl.as_ref(),
            layer.hue,
            layer.black_and_white.as_ref(),
        );
        let hsl = (!compiled_hsl.is_identity).then_some(compiled_hsl);

        let points = if layer.black_and_white.is_some() {
            None
        } else {
            let compiled = CompiledPointColours::compile(&layer.point_colours);
            (!compiled.is_identity()).then_some(compiled)
        };
        let has_linear_colour = hsl.is_some() || points.is_some();

        let vignette = layer
            .vignette
            .as_ref()
            .filter(|v| !v.is_identity())
            .map(|v| v.compile(width, height));

        let looks = layer.looks.as_ref().filter(|l| !l.is_identity()).cloned();
        let has_bloom = looks
            .as_ref()
            .is_some_and(|l| l.has_glow() || l.has_halation());
        let has_tone_mapper = looks.as_ref().is_some_and(|l| l.has_tone_mapper());

        let lut_intensity = if layer.lut.is_some() {
            layer.lut_intensity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let lut = if let (Some(lut_ref), true) = (&layer.lut, lut_intensity > 0.0) {
            let provided = mask_luts.get(&lut_ref.sha256).ok_or_else(|| {
                Error::Refused(format!(
                    "mask '{mask_name}' requires 3D LUT '{}' ({}), but it was not provided",
                    lut_ref.name, lut_ref.sha256
                ))
            })?;
            if provided.sha256 != lut_ref.sha256 {
                return Err(Error::Refused(format!(
                    "LUT sha256 mismatch for '{}' on mask '{mask_name}': recipe expected {}, but provided LUT has {}",
                    lut_ref.name, lut_ref.sha256, provided.sha256
                )));
            }
            Some(provided)
        } else {
            None
        };
        let lut_is_unit = lut.is_some_and(|l| l.is_unit_domain());

        // Single-tool layers stay exact; only layers with 2+ display tools ask for a bake (ML-5).
        let baked_display = if layer_should_bake_display(layer) {
            baked_provider.and_then(|provider| provider(mask))
        } else {
            None
        };
        let (curves, grading) = if baked_display.is_some() {
            (None, None)
        } else {
            let curves = layer
                .curves
                .as_ref()
                .filter(|c| !c.is_identity())
                .map(|c| ToneCurvesTable::from_recipe(Some(c)));
            let grading = layer
                .grading
                .as_ref()
                .filter(|g| !g.is_identity())
                .map(|g| CompiledGradingTable::from_recipe(Some(g)));
            (curves, grading)
        };
        let has_display_colour =
            baked_display.is_some() || curves.is_some() || grading.is_some() || lut.is_some();

        let grain = layer.grain.as_ref().filter(|g| !g.is_identity()).map(|g| {
            let seed = format!("{source_sha256}:{mask_id}");
            g.compile(&seed)
        });

        Ok(Self {
            mask_idx,
            hsl,
            points,
            has_linear_colour,
            vignette,
            looks,
            has_bloom,
            has_tone_mapper,
            curves,
            grading,
            lut,
            lut_intensity,
            lut_is_unit,
            baked_display,
            has_display_colour,
            grain,
        })
    }

    #[inline(always)]
    pub fn has_looks(&self) -> bool {
        self.has_bloom || self.has_tone_mapper
    }

    /// Linear colour group: point colour (ignored when B&W is set) + hue/HSL/B&W, blended once by `w`.
    #[inline(always)]
    pub fn apply_linear_colour(&self, r: f32, g: f32, b: f32, w: f32) -> (f32, f32, f32) {
        if w <= 0.0 || !self.has_linear_colour {
            return (r, g, b);
        }
        let (lr, lg, lb) = match (&self.points, &self.hsl) {
            (None, Some(hsl)) => hsl.apply_linear_srgb(r, g, b),
            (Some(points), hsl_opt) => {
                let (l, a, b_val) = super::color::linear_srgb_to_oklab(r, g, b);
                let (l_pt, a_pt, b_pt) = points.apply(l, a, b_val);
                let (final_l, final_a, final_b) = match hsl_opt {
                    Some(hsl) => {
                        let c_sq = a_pt * a_pt + b_pt * b_pt;
                        hsl.apply_with_c_sq(l_pt, a_pt, b_pt, c_sq)
                    }
                    None => (l_pt, a_pt, b_pt),
                };
                let (hr, hg, hb) = super::color::oklab_to_linear_srgb(final_l, final_a, final_b);
                (hr.max(0.0), hg.max(0.0), hb.max(0.0))
            }
            (None, None) => return (r, g, b),
        };
        blend_rgb(r, g, b, lr, lg, lb, w)
    }

    /// Vignette group in linear light, using row-hoisted `(v, v2)`, blended by `w`.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    pub fn apply_vignette_with_v(
        &self,
        r: f32,
        g: f32,
        b: f32,
        x_f: f32,
        v: f32,
        v2: f32,
        w: f32,
    ) -> (f32, f32, f32) {
        if w <= 0.0 {
            return (r, g, b);
        }
        let Some(ref vig) = self.vignette else {
            return (r, g, b);
        };
        let gain = vig.gain_with_v(x_f, v, v2);
        blend_rgb(r, g, b, r * gain, g * gain, b * gain, w)
    }

    /// Looks group in linear light: bloom sample added × `w`, and optional ACES tone mapper blended by `w`.
    #[inline(always)]
    pub fn apply_looks(
        &self,
        r: f32,
        g: f32,
        b: f32,
        bloom_sample: Option<[f32; 3]>,
        w: f32,
    ) -> (f32, f32, f32) {
        if w <= 0.0 {
            return (r, g, b);
        }
        if !self.has_tone_mapper {
            return match bloom_sample {
                Some(bv) => {
                    if w >= 1.0 {
                        (r + bv[0], g + bv[1], b + bv[2])
                    } else {
                        (r + w * bv[0], g + w * bv[1], b + w * bv[2])
                    }
                }
                None => (r, g, b),
            };
        }
        let (mut lr, mut lg, mut lb) = match bloom_sample {
            Some(bv) => (r + bv[0], g + bv[1], b + bv[2]),
            None => (r, g, b),
        };
        lr = aces_narkowicz(lr);
        lg = aces_narkowicz(lg);
        lb = aces_narkowicz(lb);
        blend_rgb(r, g, b, lr, lg, lb, w)
    }

    /// Display colour group: curves → grading → 3D LUT at `lut_intensity`, blended once by `w`.
    #[inline(always)]
    pub fn apply_display_colour(&self, r: f32, g: f32, b: f32, w: f32) -> (f32, f32, f32) {
        if w <= 0.0 || !self.has_display_colour {
            return (r, g, b);
        }
        let [lr, lg, lb] = if let Some(ref baked) = self.baked_display {
            baked.sample(r, g, b)
        } else {
            eval_display_colour(
                self.curves.as_ref(),
                self.grading.as_ref(),
                self.lut,
                self.lut_intensity,
                self.lut_is_unit,
                r,
                g,
                b,
            )
        };
        let (out_r, out_g, out_b) = blend_rgb(r, g, b, lr, lg, lb, w);
        (
            out_r.clamp(0.0, 1.0),
            out_g.clamp(0.0, 1.0),
            out_b.clamp(0.0, 1.0),
        )
    }

    /// Precomputes vertical grain row parameters for output row `y_f`.
    #[inline]
    pub fn grain_row_params(&self, y_f: f32, inv_w: f32) -> Option<RowGrainParams> {
        self.grain.as_ref().map(|g| {
            let py1 = (y_f + 0.5) * inv_w * g.k_base;
            g.row_params(py1)
        })
    }

    /// Film grain group in display domain: mask grain delta × `w`.
    #[inline(always)]
    pub fn apply_grain_with_row(
        &self,
        r: f32,
        g: f32,
        b: f32,
        u: f32,
        rp: &RowGrainParams,
        w: f32,
    ) -> (f32, f32, f32) {
        if w <= 0.0 {
            return (r, g, b);
        }
        let Some(ref grain) = self.grain else {
            return (r, g, b);
        };
        let delta = grain.sample_delta_with_row(u, rp, r, g, b) * w;
        (
            (r + delta).clamp(0.0, 1.0),
            (g + delta).clamp(0.0, 1.0),
            (b + delta).clamp(0.0, 1.0),
        )
    }
}

/// All non-identity mask layers of one render, in list order.
pub struct CompiledLayers<'a> {
    pub layers: Vec<CompiledLayer<'a>>,
    pub has_linear_colour: bool,
    pub has_vignette: bool,
    pub has_looks: bool,
    pub has_display_colour: bool,
    pub has_grain: bool,
}

impl<'a> CompiledLayers<'a> {
    /// Compiles layers for all active masks whose `layer` is non-identity.
    ///
    /// Returns `Ok(None)` when no active mask carries a layer, so callers take the exact
    /// unlayered code path without allocating or branching per pixel.
    pub fn compile(
        recipe: &AdjustmentRecipe,
        compiled_masks: Option<&CompiledMasks>,
        mask_luts: &'a MaskLuts,
        width: u32,
        height: u32,
        baked_provider: Option<BakedDisplayProvider<'_>>,
    ) -> Result<Option<Self>, Error> {
        validate_mask_luts(recipe, mask_luts)?;
        let Some(compiled_masks) = compiled_masks else {
            return Ok(None);
        };

        let active_masks = compiled_masks.active_masks();
        let mut layers = Vec::new();
        let mut active_idx = 0usize;

        for mask in &recipe.masks {
            if mask.is_identity() {
                continue;
            }
            debug_assert!(active_idx < active_masks.len());
            debug_assert_eq!(active_masks[active_idx].id, mask.id);
            if !mask.layer.is_identity() {
                layers.push(CompiledLayer::compile(
                    active_idx,
                    mask,
                    mask_luts,
                    width,
                    height,
                    &recipe.source_sha256,
                    baked_provider,
                )?);
            }
            active_idx += 1;
        }

        if layers.is_empty() {
            return Ok(None);
        }

        let has_linear_colour = layers.iter().any(|l| l.has_linear_colour);
        let has_vignette = layers.iter().any(|l| l.vignette.is_some());
        let has_looks = layers.iter().any(|l| l.has_looks());
        let has_display_colour = layers.iter().any(|l| l.has_display_colour);
        let has_grain = layers.iter().any(|l| l.grain.is_some());

        Ok(Some(Self {
            layers,
            has_linear_colour,
            has_vignette,
            has_looks,
            has_display_colour,
            has_grain,
        }))
    }

    /// True if any stage after the linear adjustment pass needs saved per-pixel weights.
    #[inline]
    pub fn needs_post_linear_weights(&self) -> bool {
        self.has_vignette || self.has_looks || self.has_display_colour || self.has_grain
    }
}

/// Per-pixel mask weights recorded once during export's linear pass (reading the base pixel for
/// range masks) and reused by vignette, looks, display colour and grain (plan decision 6).
///
/// Stored interleaved as `u16` (`0` = 0.0 exact, `65535` = 1.0 exact, step 1.5e-5 < 0.5 16-bit
/// code value) so reading all layers for one pixel hits a single cache line.
pub struct WeightPlanes {
    pub width: usize,
    pub height: usize,
    pub layer_count: usize,
    pub data: Vec<u16>,
}

impl WeightPlanes {
    pub fn new(width: u32, height: u32, layer_count: usize) -> Self {
        let len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(layer_count))
            .expect("weight planes size overflow");
        Self {
            width: width as usize,
            height: height as usize,
            layer_count,
            data: vec![0u16; len],
        }
    }

    #[inline(always)]
    pub fn encode(w: f32) -> u16 {
        if w <= 0.0 {
            0
        } else if w >= 1.0 {
            u16::MAX
        } else {
            (w * 65535.0 + 0.5) as u16
        }
    }

    #[inline(always)]
    pub fn decode(v: u16) -> f32 {
        if v == 0 {
            0.0
        } else if v == u16::MAX {
            1.0
        } else {
            v as f32 * (1.0 / 65535.0)
        }
    }

    #[inline(always)]
    pub fn row(&self, y: usize) -> &[u16] {
        let row_len = self.width * self.layer_count;
        let start = y * row_len;
        &self.data[start..start + row_len]
    }
}

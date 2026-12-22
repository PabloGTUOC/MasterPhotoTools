//! The colour and adjustment engine (ED-1, ED-2, ED-4).

pub mod brush;
pub mod color;
pub mod curves;
pub mod detail;
pub mod geometry;
pub mod grading;
pub mod grain;
pub mod hsl;
pub mod icc;
pub mod layers;
pub mod looks;
pub mod lut;
pub mod masks;
pub mod pipeline;
pub mod point_colour;
pub mod preview;
pub mod raster;
pub mod vignette;

pub use crate::tools::lut_library::MaskLuts;
pub use brush::{BrushCache, BrushRaster, Stroke};
pub use color::{
    linear_srgb_to_oklab, oklab_to_linear_srgb, rotate_hue_oklch, rotate_hue_oklch_sincos,
};
pub use curves::{CurvePoint, CurveTable, MonotoneSpline, ToneCurves, ToneCurvesTable};
pub use detail::{apply_detail, combine_detail, Detail};
pub use geometry::{
    aspect_ratio_from_preset, largest_inscribed_rect, preset_to_normalized_crop, Geometry,
    GeometryPlan, NormalizedCrop, MIN_CROP_DIMENSION,
};
pub use grading::{ColorGrading, ColorWheel, CompiledGradingTable};
pub use grain::{CompiledGrain, FilmGrain};
pub use hsl::{BlackAndWhite, CompiledHslTable, HslAdjustments, HslBand};
pub use layers::{
    eval_display_colour, layer_should_bake_display, validate_mask_luts, BakedDisplayColour,
    BakedDisplayProvider, CompiledLayer, CompiledLayers, BAKED_DISPLAY_SIZE,
};
pub use looks::{aces_narkowicz, apply_looks_linear, LookEffects, HALATION_TINT};
pub use lut::{Lut, MAX_LUT_SIZE, MIN_LUT_SIZE};
pub use masks::{
    blend_local_detail, AutoTarget, CompiledMask, CompiledMasks, LocalAdjustments, LocalDetail,
    Mask, MaskComponent, MaskKind, MaskLayer, MaskOp, ObjectClick,
};
pub use pipeline::{
    apply_recipe, apply_recipe_with_mask_luts, apply_recipe_with_orientation, decode_image,
    linear_to_srgb, linear_to_u16, linear_to_u8, srgb_to_linear, tone_weights, u16_to_linear,
    u8_to_linear, validate_lut, white_black_weights, AdjustmentRecipe, ImageBuffer, LinearBuffer,
    LutRef, Snapshot, Version, SRGB_TO_LINEAR_U16, SRGB_TO_LINEAR_U8,
};
pub use point_colour::{CompiledPointColours, PickedColour, PointColour};
pub use preview::{
    downscale_image_buffer, drag_uses_light_proxy, encode_preview_frame, fit_full_edge,
    render_rgba_frame, AutoTone, PreviewSession, PreviewStage, RgbaFrame, WhiteBalancePick,
    DRAG_LIGHT_MAX_EDGE, DRAG_MAX_EDGE, FULL_MAX_EDGE, PREVIEW_FRAME_HEADER_LEN, SETTLE_MAX_EDGE,
};
pub use raster::{CoverageRaster, StoredRaster};
pub use vignette::{CompiledVignette, Vignette};

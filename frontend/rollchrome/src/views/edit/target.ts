/**
 * Single mapping between Edit's adjustment controls and the active edit target
 * (either the whole photograph's `AdjustmentRecipe` or the selected `Mask`).
 *
 * Why there is one mapping: if sections, reset handlers and eyedroppers each
 * branched on `selectedMask` to decide which field to read or write, two places
 * would inevitably disagree (for example over `hue`, sharpening amount's legacy
 * `sharpness` fold, or unset `sharpen_radius`/`sharpen_masking`). Everything in
 * the panel reads and writes through the reactive target returned here.
 */
import { computed, reactive, type ComputedRef, type Ref } from 'vue';
import type {
  AdjustmentRecipe,
  BlackAndWhite,
  ColorGrading,
  CurvePoint,
  Detail,
  FilmGrain,
  HslAdjustments,
  LocalAdjustments,
  LocalDetail,
  LookEffects,
  LutRef,
  Mask,
  MaskLayer,
  PointColour,
  ToneCurves,
  Vignette,
} from '@host/api';

const HSL_KEYS: ReadonlyArray<keyof HslAdjustments> = [
  'red',
  'orange',
  'yellow',
  'green',
  'aqua',
  'blue',
  'purple',
  'magenta',
];

export function createDefaultDetail(): Detail {
  return {
    sharpen_amount: 0,
    sharpen_radius: 1.0,
    sharpen_masking: 0,
    noise_luminance: 0,
    noise_colour: 0,
    hot_pixels: false,
    clarity: 0,
    texture: 0,
    dehaze: 0,
  };
}

export function createIdentityCurves(): ToneCurves {
  return {
    luma: [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ],
    red: [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ],
    green: [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ],
    blue: [
      { x: 0, y: 0 },
      { x: 1, y: 1 },
    ],
  };
}

export function createIdentityHsl(): HslAdjustments {
  return {
    red: { hue: 0, saturation: 0, luminance: 0 },
    orange: { hue: 0, saturation: 0, luminance: 0 },
    yellow: { hue: 0, saturation: 0, luminance: 0 },
    green: { hue: 0, saturation: 0, luminance: 0 },
    aqua: { hue: 0, saturation: 0, luminance: 0 },
    blue: { hue: 0, saturation: 0, luminance: 0 },
    purple: { hue: 0, saturation: 0, luminance: 0 },
    magenta: { hue: 0, saturation: 0, luminance: 0 },
  };
}

export function createIdentityGrading(): ColorGrading {
  return {
    shadows: { hue: 0, saturation: 0, luminance: 0 },
    midtones: { hue: 0, saturation: 0, luminance: 0 },
    highlights: { hue: 0, saturation: 0, luminance: 0 },
    global: { hue: 0, saturation: 0, luminance: 0 },
    blending: 50,
    balance: 0,
  };
}

export function createDefaultLooks(): LookEffects {
  return {
    glow_amount: 0,
    glow_threshold: 70,
    glow_radius: 30,
    halation_amount: 0,
    halation_threshold: 80,
    halation_radius: 20,
    tone_mapper: null,
  };
}

export function createDefaultVignette(): Vignette {
  return {
    amount: 0,
    midpoint: 50,
    roundness: 0,
    feather: 50,
  };
}

export function createDefaultGrain(): FilmGrain {
  return {
    amount: 0,
    size: 25,
    roughness: 50,
  };
}

export const ZERO_LOCAL_ADJUSTMENTS: LocalAdjustments = {
  exposure: 0,
  contrast: 0,
  highlights: 0,
  shadows: 0,
  whites: 0,
  blacks: 0,
  brightness: 0,
  temperature: 0,
  tint: 0,
  saturation: 0,
  vibrance: 0,
};

export const ZERO_LOCAL_DETAIL: LocalDetail = {
  clarity: 0,
  texture: 0,
  dehaze: 0,
  sharpness: 0,
  noise_luminance: 0,
  noise_colour: 0,
  sharpen_amount: 0,
  sharpen_radius: null,
  sharpen_masking: null,
  hot_pixels: false,
};

function isChannelIdentity(points?: CurvePoint[]): boolean {
  if (!points || points.length === 0) return true;
  if (points.length !== 2) return false;
  return (
    Math.abs(points[0].x) < 1e-4 &&
    Math.abs(points[0].y) < 1e-4 &&
    Math.abs(points[1].x - 1) < 1e-4 &&
    Math.abs(points[1].y - 1) < 1e-4
  );
}

export function isCurvesIdentity(curves?: ToneCurves | null): boolean {
  if (!curves) return true;
  return (
    isChannelIdentity(curves.luma) &&
    isChannelIdentity(curves.red) &&
    isChannelIdentity(curves.green) &&
    isChannelIdentity(curves.blue)
  );
}

export function isHslIdentity(hsl?: HslAdjustments | null): boolean {
  if (!hsl) return true;
  return HSL_KEYS.every((k) => {
    const b = hsl[k];
    return !b || (b.hue === 0 && b.saturation === 0 && b.luminance === 0);
  });
}

export function isGradingIdentity(grading?: ColorGrading | null): boolean {
  if (!grading) return true;
  const wheels = [grading.shadows, grading.midtones, grading.highlights, grading.global];
  return (
    wheels.every((w) => !w || (w.saturation === 0 && w.luminance === 0)) &&
    (grading.blending ?? 50) === 50 &&
    (grading.balance ?? 0) === 0
  );
}

export function isLooksIdentity(looks?: LookEffects | null): boolean {
  if (!looks) return true;
  return (
    Math.abs(looks.glow_amount ?? 0) < 1e-4 &&
    Math.abs(looks.halation_amount ?? 0) < 1e-4 &&
    (!looks.tone_mapper || looks.tone_mapper === 'none')
  );
}

export function isVignetteIdentity(vignette?: Vignette | null): boolean {
  if (!vignette) return true;
  return Math.abs(vignette.amount ?? 0) < 1e-4;
}

export function isGrainIdentity(grain?: FilmGrain | null): boolean {
  if (!grain) return true;
  return Math.abs(grain.amount ?? 0) < 1e-4;
}

/** True when every field of a mask's `layer` is at rest (matches `MaskLayer::is_identity`). */
export function isMaskLayerAtRest(layer?: MaskLayer | null): boolean {
  if (!layer) return true;
  return (
    isCurvesIdentity(layer.curves) &&
    isHslIdentity(layer.hsl) &&
    (layer.hue ?? 0) === 0 &&
    layer.black_and_white == null &&
    (!layer.point_colours || layer.point_colours.length === 0) &&
    isGradingIdentity(layer.grading) &&
    (!layer.lut || (layer.lut_intensity ?? 1.0) === 0) &&
    isLooksIdentity(layer.looks) &&
    isVignetteIdentity(layer.vignette) &&
    isGrainIdentity(layer.grain)
  );
}

/** True when every field of a mask's `detail` is at rest (matches `LocalDetail::is_zero`). */
export function isMaskDetailAtRest(detail?: LocalDetail | null): boolean {
  if (!detail) return true;
  return (
    (detail.clarity ?? 0) === 0 &&
    (detail.texture ?? 0) === 0 &&
    (detail.dehaze ?? 0) === 0 &&
    (detail.sharpness ?? 0) === 0 &&
    (detail.noise_luminance ?? 0) === 0 &&
    (detail.noise_colour ?? 0) === 0 &&
    (detail.sharpen_amount ?? 0) === 0 &&
    (detail.sharpen_radius ?? null) === null &&
    (detail.sharpen_masking ?? null) === null &&
    !(detail.hot_pixels ?? false)
  );
}

function ensureMaskLayer(mask: Mask): MaskLayer {
  if (!mask.layer) {
    mask.layer = { lut_intensity: 1.0 };
  }
  return mask.layer;
}

function pruneMaskLayer(mask: Mask): void {
  if (mask.layer && isMaskLayerAtRest(mask.layer)) {
    delete mask.layer;
  }
}

function ensureMaskDetail(mask: Mask): LocalDetail {
  if (!mask.detail) {
    mask.detail = { ...ZERO_LOCAL_DETAIL };
  }
  return mask.detail;
}

export interface EditTargetDetail {
  clarity: number;
  texture: number;
  dehaze: number;
  sharpen_amount: number;
  sharpen_radius: number;
  sharpen_masking: number;
  noise_luminance: number;
  noise_colour: number;
  hot_pixels: boolean;
}

export interface EditTarget {
  exposure: number;
  contrast: number;
  highlights: number;
  shadows: number;
  whites: number;
  blacks: number;
  brightness: number;
  temperature: number;
  tint: number;
  saturation: number;
  vibrance: number;
  hue: number;
  curves: ToneCurves | null | undefined;
  hsl: HslAdjustments | null | undefined;
  black_and_white: BlackAndWhite | null | undefined;
  point_colours: PointColour[];
  grading: ColorGrading | null | undefined;
  lut: LutRef | null | undefined;
  lut_intensity: number;
  looks: LookEffects | null | undefined;
  detail: EditTargetDetail;
  vignette: Vignette | null | undefined;
  grain: FilmGrain | null | undefined;
  /** Resets sharpening, noise reduction and hot pixels on the active target. */
  resetDetail: () => void;
  /** Applies a white-balance pick to the active target (for a mask, mask = picked - global). */
  applyWhiteBalancePick: (temperature: number, tint: number) => {
    temperature: number;
    tint: number;
    clamped: boolean;
  };
}

export function useEditTarget(
  recipe: Ref<AdjustmentRecipe>,
  selectedMask: ComputedRef<Mask | null> | Ref<Mask | null>,
): EditTarget {
  function ensureGlobalDetail(): Detail {
    if (!recipe.value.detail) {
      recipe.value.detail = createDefaultDetail();
    }
    return recipe.value.detail;
  }

  function localField(key: keyof LocalAdjustments) {
    return computed<number>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.adjustments[key] ?? 0) : (recipe.value[key] ?? 0);
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) {
          m.adjustments[key] = val;
        } else {
          recipe.value[key] = val;
        }
      },
    });
  }

  const detail = reactive({
    clarity: computed<number>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.detail?.clarity ?? 0) : (recipe.value.detail?.clarity ?? 0);
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) ensureMaskDetail(m).clarity = val;
        else ensureGlobalDetail().clarity = val;
      },
    }),
    texture: computed<number>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.detail?.texture ?? 0) : (recipe.value.detail?.texture ?? 0);
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) ensureMaskDetail(m).texture = val;
        else ensureGlobalDetail().texture = val;
      },
    }),
    dehaze: computed<number>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.detail?.dehaze ?? 0) : (recipe.value.detail?.dehaze ?? 0);
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) ensureMaskDetail(m).dehaze = val;
        else ensureGlobalDetail().dehaze = val;
      },
    }),
    sharpen_amount: computed<number>({
      get: () => {
        const m = selectedMask.value;
        if (m) {
          // Fold legacy v3 `sharpness` (0..100, x1.5) into Amount (0..150) on read.
          return (m.detail?.sharpen_amount ?? 0) + (m.detail?.sharpness ?? 0) * 1.5;
        }
        return recipe.value.detail?.sharpen_amount ?? 0;
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) {
          const d = ensureMaskDetail(m);
          d.sharpen_amount = val;
          d.sharpness = 0;
        } else {
          ensureGlobalDetail().sharpen_amount = val;
        }
      },
    }),
    sharpen_radius: computed<number>({
      get: () => {
        const m = selectedMask.value;
        if (m) {
          return m.detail?.sharpen_radius ?? recipe.value.detail?.sharpen_radius ?? 1.0;
        }
        return recipe.value.detail?.sharpen_radius ?? 1.0;
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) ensureMaskDetail(m).sharpen_radius = val;
        else ensureGlobalDetail().sharpen_radius = val;
      },
    }),
    sharpen_masking: computed<number>({
      get: () => {
        const m = selectedMask.value;
        if (m) {
          return m.detail?.sharpen_masking ?? recipe.value.detail?.sharpen_masking ?? 0;
        }
        return recipe.value.detail?.sharpen_masking ?? 0;
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) ensureMaskDetail(m).sharpen_masking = val;
        else ensureGlobalDetail().sharpen_masking = val;
      },
    }),
    noise_luminance: computed<number>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.detail?.noise_luminance ?? 0) : (recipe.value.detail?.noise_luminance ?? 0);
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) ensureMaskDetail(m).noise_luminance = val;
        else ensureGlobalDetail().noise_luminance = val;
      },
    }),
    noise_colour: computed<number>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.detail?.noise_colour ?? 0) : (recipe.value.detail?.noise_colour ?? 0);
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) ensureMaskDetail(m).noise_colour = val;
        else ensureGlobalDetail().noise_colour = val;
      },
    }),
    hot_pixels: computed<boolean>({
      get: () => {
        const m = selectedMask.value;
        return m ? Boolean(m.detail?.hot_pixels) : Boolean(recipe.value.detail?.hot_pixels);
      },
      set: (val: boolean) => {
        const m = selectedMask.value;
        if (m) ensureMaskDetail(m).hot_pixels = val;
        else ensureGlobalDetail().hot_pixels = val;
      },
    }),
  });

  function resetDetail() {
    const m = selectedMask.value;
    if (m) {
      const d = ensureMaskDetail(m);
      d.sharpen_amount = 0;
      d.sharpness = 0;
      d.sharpen_radius = null;
      d.sharpen_masking = null;
      d.noise_luminance = 0;
      d.noise_colour = 0;
      d.hot_pixels = false;
    } else {
      const d = ensureGlobalDetail();
      d.sharpen_amount = 0;
      d.sharpen_radius = 1.0;
      d.sharpen_masking = 0;
      d.noise_luminance = 0;
      d.noise_colour = 0;
      d.hot_pixels = false;
    }
  }

  function applyWhiteBalancePick(temperature: number, tint: number) {
    const pickedTemp = Math.round(temperature);
    const pickedTint = Math.round(tint);
    const m = selectedMask.value;
    if (m) {
      const rawTemp = pickedTemp - (recipe.value.temperature ?? 0);
      const rawTint = pickedTint - (recipe.value.tint ?? 0);
      const clampedTemp = Math.max(-100, Math.min(100, rawTemp));
      const clampedTint = Math.max(-100, Math.min(100, rawTint));
      m.adjustments.temperature = clampedTemp;
      m.adjustments.tint = clampedTint;
      return {
        temperature: clampedTemp,
        tint: clampedTint,
        clamped: clampedTemp !== rawTemp || clampedTint !== rawTint,
      };
    }
    const clampedTemp = Math.max(-100, Math.min(100, pickedTemp));
    const clampedTint = Math.max(-100, Math.min(100, pickedTint));
    recipe.value.temperature = clampedTemp;
    recipe.value.tint = clampedTint;
    return {
      temperature: clampedTemp,
      tint: clampedTint,
      clamped: clampedTemp !== pickedTemp || clampedTint !== pickedTint,
    };
  }

  return reactive({
    exposure: localField('exposure'),
    contrast: localField('contrast'),
    highlights: localField('highlights'),
    shadows: localField('shadows'),
    whites: localField('whites'),
    blacks: localField('blacks'),
    brightness: localField('brightness'),
    temperature: localField('temperature'),
    tint: localField('tint'),
    saturation: localField('saturation'),
    vibrance: localField('vibrance'),
    hue: computed<number>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.hue ?? 0) : (recipe.value.hue ?? 0);
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) {
          if (val === 0) {
            if (m.layer) {
              delete m.layer.hue;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).hue = val;
          }
        } else {
          recipe.value.hue = val;
        }
      },
    }),
    curves: computed<ToneCurves | null | undefined>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.curves ?? null) : recipe.value.curves;
      },
      set: (val: ToneCurves | null | undefined) => {
        const m = selectedMask.value;
        if (m) {
          if (!val || isCurvesIdentity(val)) {
            if (m.layer) {
              delete m.layer.curves;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).curves = val;
          }
        } else {
          recipe.value.curves = val ?? createIdentityCurves();
        }
      },
    }),
    hsl: computed<HslAdjustments | null | undefined>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.hsl ?? null) : recipe.value.hsl;
      },
      set: (val: HslAdjustments | null | undefined) => {
        const m = selectedMask.value;
        if (m) {
          if (!val || isHslIdentity(val)) {
            if (m.layer) {
              delete m.layer.hsl;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).hsl = val;
          }
        } else {
          recipe.value.hsl = val ?? createIdentityHsl();
        }
      },
    }),
    black_and_white: computed<BlackAndWhite | null | undefined>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.black_and_white ?? null) : recipe.value.black_and_white;
      },
      set: (val: BlackAndWhite | null | undefined) => {
        const m = selectedMask.value;
        if (m) {
          if (!val) {
            if (m.layer) {
              delete m.layer.black_and_white;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).black_and_white = val;
          }
        } else {
          recipe.value.black_and_white = val ?? null;
        }
      },
    }),
    point_colours: computed<PointColour[]>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.point_colours ?? []) : (recipe.value.point_colours ?? []);
      },
      set: (val: PointColour[]) => {
        const m = selectedMask.value;
        if (m) {
          if (!val || val.length === 0) {
            if (m.layer) {
              delete m.layer.point_colours;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).point_colours = val;
          }
        } else {
          recipe.value.point_colours = val;
        }
      },
    }),
    grading: computed<ColorGrading | null | undefined>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.grading ?? null) : recipe.value.grading;
      },
      set: (val: ColorGrading | null | undefined) => {
        const m = selectedMask.value;
        if (m) {
          if (!val || isGradingIdentity(val)) {
            if (m.layer) {
              delete m.layer.grading;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).grading = val;
          }
        } else {
          recipe.value.grading = val ?? createIdentityGrading();
        }
      },
    }),
    lut: computed<LutRef | null | undefined>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.lut ?? null) : (recipe.value.lut ?? null);
      },
      set: (val: LutRef | null | undefined) => {
        const m = selectedMask.value;
        if (m) {
          if (!val) {
            if (m.layer) {
              delete m.layer.lut;
              pruneMaskLayer(m);
            }
          } else {
            const layer = ensureMaskLayer(m);
            layer.lut = val;
            if (layer.lut_intensity === undefined) {
              layer.lut_intensity = 1.0;
            }
          }
        } else {
          recipe.value.lut = val ?? null;
        }
      },
    }),
    lut_intensity: computed<number>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.lut_intensity ?? 1.0) : (recipe.value.lut_intensity ?? 1.0);
      },
      set: (val: number) => {
        const m = selectedMask.value;
        if (m) {
          if (m.layer || val !== 1.0) {
            ensureMaskLayer(m).lut_intensity = val;
            if (!m.layer?.lut) {
              pruneMaskLayer(m);
            }
          }
        } else {
          recipe.value.lut_intensity = val;
        }
      },
    }),
    looks: computed<LookEffects | null | undefined>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.looks ?? null) : recipe.value.looks;
      },
      set: (val: LookEffects | null | undefined) => {
        const m = selectedMask.value;
        if (m) {
          if (!val) {
            if (m.layer) {
              delete m.layer.looks;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).looks = val;
          }
        } else {
          recipe.value.looks = val ?? null;
        }
      },
    }),
    detail,
    vignette: computed<Vignette | null | undefined>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.vignette ?? null) : recipe.value.vignette;
      },
      set: (val: Vignette | null | undefined) => {
        const m = selectedMask.value;
        if (m) {
          if (!val) {
            if (m.layer) {
              delete m.layer.vignette;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).vignette = val;
          }
        } else {
          recipe.value.vignette = val ?? null;
        }
      },
    }),
    grain: computed<FilmGrain | null | undefined>({
      get: () => {
        const m = selectedMask.value;
        return m ? (m.layer?.grain ?? null) : recipe.value.grain;
      },
      set: (val: FilmGrain | null | undefined) => {
        const m = selectedMask.value;
        if (m) {
          if (!val) {
            if (m.layer) {
              delete m.layer.grain;
              pruneMaskLayer(m);
            }
          } else {
            ensureMaskLayer(m).grain = val;
          }
        } else {
          recipe.value.grain = val ?? null;
        }
      },
    }),
    resetDetail,
    applyWhiteBalancePick,
  });
}

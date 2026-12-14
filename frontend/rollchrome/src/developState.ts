/**
 * Module-level state for Develop view (RP-1).
 *
 * Held at module level (as `recipeClipboard.ts` does), so it survives moving
 * between tabs, which unmounts the Develop view. Nothing is written to disk.
 */
import { ref } from 'vue';
import type { HistogramMode } from './components/Histogram.vue';
import type { DevelopOutput, Grain, OutputFormat } from './api';

export interface PhotoAssignment {
  look: string | null;
  exposure_ev: number;
  grain?: Grain;
  noise_reduction?: number;
  /** Lens correction (DV-9); absent means on, the default for a photograph. */
  lens_correction?: boolean;
  /** Capture sharpening 0–100 (DV-10); absent means 50, the default for a photograph. */
  capture_sharpening?: number;
  /** Luminance noise reduction 0–100 for Apple's neutral (AR-2); null/absent means Apple's default. */
  apple_noise_reduction?: number | null;
  /** Capture sharpness 0–100 for Apple's neutral (AR-2); null/absent means Apple's default. */
  apple_sharpness?: number | null;
  /** White-balance temperature in kelvin (2000–12000) (QL-2); null/absent means as shot. */
  temperature?: number | null;
  /** Tint adjustment (-100..100) (QL-2); absent means 0. */
  tint?: number;
  /** Contrast adjustment (-100..100) (QL-2); absent means 0. */
  contrast?: number;
  /** Highlights adjustment (-100..100) (QL-2); absent means 0. */
  highlights?: number;
  /** Shadows adjustment (-100..100) (QL-2); absent means 0. */
  shadows?: number;
  /** Wratten 85B daylight filter for tungsten film stocks (QL-1c); absent means false. */
  daylight_filter?: boolean;
}

export const moduleFolder = ref('');
export const moduleAssignments = ref<Record<string, PhotoAssignment>>({});
export const moduleSelection = ref<string[]>([]);
export const moduleLastClicked = ref<string | null>(null);
/**
 * The look id that develops a photograph with no look applied (DV-7); `null` leaves it out. Kept
 * here rather than in the API client so the view's harness, which replaces that client, has it too.
 */
export const NEUTRAL_LOOK = 'neutral';
export const NEUTRAL_ROLLCHROME_LOOK = 'neutral-rollchrome';

export const moduleFormat = ref<OutputFormat>({ kind: 'jpeg', quality: 95 });
/** Output folder, long edge and JPEG + TIFF (DV-7). */
export const moduleOutput = ref<DevelopOutput>({ also_tiff: false, long_edge: null, folder: null });
export const moduleScope = ref<'all' | 'selected'>('all');
export const moduleInspectorTab = ref<'look' | 'light' | 'output'>('look');
export const moduleHistogramMode = ref<HistogramMode>('rgb');
export const moduleJobId = ref<string | null>(null);
export const moduleIsDeveloping = ref(false);

/**
 * Stub client for check:edit measurement harness.
 *
 * Implements the Tauri desktop API interface with simulated core rendering delays
 * matching ED-4 measured benchmarks (8.3 ms drag, 35.0 ms settle) and returns
 * appropriately sized RGBA frames (1280x854 drag, 2560x1708 settle).
 */
import type {
  AdjustmentRecipe,
  AutoTone,
  BrowserEntry,
  BuiltinLookInfo,
  Detail,
  EditableEntryDto,
  ExportOptions,
  ExportResult,
  LutEntry,
  LutLibraryList,
  LutRef,
  OpenPreviewResult,
  PickedColour,
  PreviewStage,
  WhiteBalancePick,
} from '../../src/api';
import { EditHistory } from '../../src/editHistory';

export interface StubState {
  rendersIssued: number;
  renders: Array<{ recipe: AdjustmentRecipe; stage: PreviewStage; time: number }>;
  customDelay: number | null;
  orientation: number;
  readOnly: boolean;
  lastSavedRecipe: AdjustmentRecipe | null;
  /** 'clipping' renders black and white bands either side of the grey, for ED-15. */
  pattern: 'grey' | 'clipping';
  /** The preset library, as core would hold it on disk (ED-17). */
  presets: Map<string, AdjustmentRecipe>;
  presetErrors: { name: string; error: string }[];
  /** ED-20: the map frames report, when a test wants something other than identity. */
  toStoredOverride: [number, number, number, number, number, number] | null;
  maskCoverageRequests: Array<{ maskId: string; stage: PreviewStage }>;
  /** ED-23: which models are on disk, downloads asked for, masks made. */
  modelsPresent: Record<string, boolean>;
  objectModelPresent: boolean;
  downloads: string[];
  cancelledJobs: string[];
  autoMaskCalls: string[];
  autoMaskDelay: number;
  autoMaskFails: string | null;
  selectObjectCalls: Array<{ sessionId: string; clicks: Array<{ u: number; v: number; add: boolean }> }>;
  selectObjectDelay: number;
  selectObjectFails: string | null;
  selectObjectHold: Promise<void> | null;
  resolveSelectObjectHold: (() => void) | null;
  /** RP-4 colour tools tracking */
  whiteBalanceCalls: Array<{ sessionId: string; x: number; y: number }>;
  whiteBalanceResult: WhiteBalancePick | null;
  whiteBalanceError: string | null;
  /** RP-10 point colour tracking */
  colourAtCalls: Array<{ sessionId: string; x: number; y: number }>;
  colourAtResult: PickedColour | null;
  colourAtError: string | null;
  autoToneCalls: string[];
  autoToneResult: AutoTone | null;
  autoToneError: string | null;
  saveCalls: Array<{ path: string; recipe: AdjustmentRecipe }>;
  recipesByPath: Record<string, AdjustmentRecipe | null>;
  exportCalls: Array<{ path: string; recipe: AdjustmentRecipe; outDir: string; startTime: number; endTime: number; options?: ExportOptions }>;
  exportFailureMap: Record<string, string>;
  exportDelay: number;
  activeExports: number;
  overlappingExportsDetected: boolean;
  refuseTemplate: boolean;
  ensureLookLutCalls: string[];
  openPreviewCalls: string[];
  activeThumbnailRequests: number;
  maxConcurrentThumbnailRequests: number;
  thumbnailRequests: string[];
  thumbnailDelayMs: number;
}

const stubState: StubState = {
  rendersIssued: 0,
  renders: [],
  customDelay: null,
  orientation: 1,
  readOnly: false,
  lastSavedRecipe: null,
  pattern: 'grey',
  presets: new Map(),
  presetErrors: [],
  toStoredOverride: null,
  maskCoverageRequests: [],
  modelsPresent: { subject: false, sky: true, people: true },
  objectModelPresent: true,
  downloads: [],
  cancelledJobs: [],
  autoMaskCalls: [],
  autoMaskDelay: 150,
  autoMaskFails: null,
  selectObjectCalls: [],
  selectObjectDelay: 50,
  selectObjectFails: null,
  selectObjectHold: null,
  resolveSelectObjectHold: null,
  whiteBalanceCalls: [],
  whiteBalanceResult: null,
  whiteBalanceError: null,
  colourAtCalls: [],
  colourAtResult: null,
  colourAtError: null,
  autoToneCalls: [],
  autoToneResult: null,
  autoToneError: null,
  saveCalls: [],
  recipesByPath: {},
  exportCalls: [],
  exportFailureMap: {},
  exportDelay: 0,
  activeExports: 0,
  overlappingExportsDetected: false,
  refuseTemplate: false,
  ensureLookLutCalls: [],
  openPreviewCalls: [],
  activeThumbnailRequests: 0,
  maxConcurrentThumbnailRequests: 0,
  thumbnailRequests: [],
  thumbnailDelayMs: 20,
};

interface StubHistogram {
  red: Uint32Array;
  green: Uint32Array;
  blue: Uint32Array;
  luminance: Uint32Array;
  pixels: number;
  highlightClipped: number;
  shadowClipped: number;
}

/** The same counts `core::media::histogram` makes, including its integer Rec. 709 luma. */
function countHistogram(buf: Uint8ClampedArray, pixels: number): StubHistogram {
  const h: StubHistogram = {
    red: new Uint32Array(256),
    green: new Uint32Array(256),
    blue: new Uint32Array(256),
    luminance: new Uint32Array(256),
    pixels,
    highlightClipped: 0,
    shadowClipped: 0,
  };
  for (let i = 0; i < pixels * 4; i += 4) {
    const r = buf[i];
    const g = buf[i + 1];
    const b = buf[i + 2];
    h.red[r] += 1;
    h.green[g] += 1;
    h.blue[b] += 1;
    h.luminance[Math.floor((2126 * r + 7152 * g + 722 * b + 5000) / 10000)] += 1;
    if (r === 255 || g === 255 || b === 255) h.highlightClipped += 1;
    if (r === 0 || g === 0 || b === 0) h.shadowClipped += 1;
  }
  return h;
}

/**
 * Counts for a uniform frame of `fill` with the two marker pixels, worked out
 * rather than counted: counting 4.4 million pixels in the stub would add tens of
 * milliseconds to every settle frame the timing checks measure.
 */
function uniformHistogram(pixels: number, fill: number, markers: number[][]): StubHistogram {
  const one = new Uint8ClampedArray(4);
  const h = countHistogram(one, 0);
  h.pixels = pixels;
  const add = (r: number, g: number, b: number, n: number) => {
    h.red[r] += n;
    h.green[g] += n;
    h.blue[b] += n;
    h.luminance[Math.floor((2126 * r + 7152 * g + 722 * b + 5000) / 10000)] += n;
    if (r === 255 || g === 255 || b === 255) h.highlightClipped += n;
    if (r === 0 || g === 0 || b === 0) h.shadowClipped += n;
  };
  add(fill, fill, fill, pixels - markers.length);
  for (const [r, g, b] of markers) add(r, g, b, 1);
  return h;
}

// Expose state globally for test assertions
declare global {
  interface Window {
    __STUB__: StubState;
    __EditHistory__: typeof EditHistory;
  }
}
if (typeof window !== 'undefined') {
  window.__STUB__ = stubState;
  window.__EditHistory__ = EditHistory;
}

// Valid 64x64 JPEG image (small generated JPEG)
const VALID_JPEG_64_B64 =
  '/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAUDBAQEAwUEBAQFBQUGBwwIBwcHBw8LCwkMEQ8SEhEPERETFhwXExQaFRERGCEYGh0dHx8fExciJCIeJBweHx7/2wBDAQUFBQcGBw4ICA4eFBEUHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh4eHh7/wAARCABAAEADASIAAhEBAxEB/8QAHwAAAQUBAQEBAQEAAAAAAAAAAAECAwQFBgcICQoL/8QAtRAAAgEDAwIEAwUFBAQAAAF9AQIDAAQRBRIhMUEGE1FhByJxFDKBkaEII0KxwRVS0fAkM2JyggkKFhcYGRolJicoKSo0NTY3ODk6Q0RFRkdISUpTVFVWV1hZWmNkZWZnaGlqc3R1dnd4eXqDhIWGh4iJipKTlJWWl5iZmqKjpKWmp6ipqrKztLW2t7i5usLDxMXGx8jJytLT1NXW19jZ2uHi4+Tl5ufo6erx8vP09fb3+Pn6/8QAHwEAAwEBAQEBAQEBAQAAAAAAAAECAwQFBgcICQoL/8QAtREAAgECBAQDBAcFBAQAAQJ3AAECAxEEBSExBhJBUQdhcRMiMoEIFEKRobHBCSMzUvAVYnLRChYkNOEl8RcYGRomJygpKjU2Nzg5OkNERUZHSElKU1RVVldYWVpjZGVmZ2hpanN0dXZ3eHl6goOEhYaHiImKkpOUlZaXmJmaoqOkpaanqKmqsrO0tba3uLm6wsPExcbHyMnK0tPU1dbX2Nna4uPk5ebn6Onq8vP09fb3+Pn6/9oADAMBAAIRAxEAPwDPooor7g+JCiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKACiiigAooooAKKKKAP//Z';
const VALID_JPEG_64_BYTES = Uint8Array.from(atob(VALID_JPEG_64_B64), (c) => c.charCodeAt(0));

// Reusable frame buffers to avoid GC pressure during rapid benchmark scrubs
const DRAG_WIDTH = 1280;
const DRAG_HEIGHT = 854;
const DRAG_LIGHT_WIDTH = 960;
const DRAG_LIGHT_HEIGHT = 640;
const SETTLE_WIDTH = 2560;
const SETTLE_HEIGHT = 1708;

const dragBuffer = new Uint8ClampedArray(DRAG_WIDTH * DRAG_HEIGHT * 4);
const dragLightBuffer = new Uint8ClampedArray(DRAG_LIGHT_WIDTH * DRAG_LIGHT_HEIGHT * 4);
const settleBuffer = new Uint8ClampedArray(SETTLE_WIDTH * SETTLE_HEIGHT * 4);

// Fill with neutral grey background by default
for (const b of [dragBuffer, dragLightBuffer, settleBuffer]) {
  for (let i = 0; i < b.length; i += 4) {
    b[i] = 118; // 18% neutral grey (~#767676)
    b[i + 1] = 118;
    b[i + 2] = 118;
    b[i + 3] = 255;
  }
}

function isMaskLayerIdentity(layer: any): boolean {
  if (!layer) return true;
  if (layer.curves) {
    for (const ch of ['luma', 'red', 'green', 'blue']) {
      const pts = layer.curves[ch];
      if (!pts || pts.length === 0) continue;
      if (pts.some((p: { x: number; y: number }) => Math.abs(p.x - p.y) > 1e-5)) return false;
    }
  }
  if (layer.hsl) {
    for (const band of Object.values(layer.hsl) as Array<{ hue?: number; saturation?: number; luminance?: number }>) {
      if ((band?.hue ?? 0) !== 0 || (band?.saturation ?? 0) !== 0 || (band?.luminance ?? 0) !== 0) {
        return false;
      }
    }
  }
  if ((layer.hue ?? 0) !== 0) return false;
  if (layer.black_and_white != null) return false;
  if (Array.isArray(layer.point_colours) && layer.point_colours.length > 0) return false;
  if (layer.grading) {
    for (const w of ['shadows', 'midtones', 'highlights', 'global']) {
      const wheel = layer.grading[w];
      if ((wheel?.saturation ?? 0) !== 0 || (wheel?.luminance ?? 0) !== 0) return false;
    }
  }
  if (layer.lut != null && (layer.lut_intensity ?? 1) > 0) return false;
  if (layer.looks) {
    if (
      (layer.looks.glow_amount ?? 0) > 0 ||
      (layer.looks.halation_amount ?? 0) > 0 ||
      layer.looks.tone_mapper != null
    ) {
      return false;
    }
  }
  if (layer.vignette && (layer.vignette.amount ?? 0) !== 0) return false;
  if (layer.grain && (layer.grain.amount ?? 0) !== 0) return false;
  return true;
}

/** Mirrors core's `drag_uses_light_proxy` (ML-5): 960 px Drag whenever an active mask carries a layer. */
function dragUsesLightProxy(recipe: AdjustmentRecipe): boolean {
  return (
    recipe.masks?.some(
      (m) => m.enabled !== false && (m.opacity ?? 1) > 0 && !isMaskLayerIdentity(m.layer),
    ) ?? false
  );
}

function isIdentityDetail(d: Detail): boolean {
  return (
    d.sharpen_amount === 0 &&
    d.noise_luminance === 0 &&
    d.noise_colour === 0 &&
    !d.hot_pixels &&
    (d.clarity === undefined || d.clarity === 0) &&
    (d.texture === undefined || d.texture === 0) &&
    (d.dehaze === undefined || d.dehaze === 0)
  );
}

export class StubDesktopApiClient {
  async health(): Promise<{ status: string; version: string }> {
    return { status: 'ok', version: 'stub' };
  }

  async roots(): Promise<string[]> {
    return ['/Volumes/Photos', '/Users/test/Pictures'];
  }

  async list(path: string): Promise<BrowserEntry[]> {
    return [
      { name: 'DCIM', is_dir: true, path: `${path}/DCIM` },
      { name: 'IMG_0001.JPG', is_dir: false, path: `${path}/IMG_0001.JPG` },
      { name: 'export', is_dir: true, path: `${path}/export` },
    ];
  }

  async openPreview(path: string): Promise<OpenPreviewResult> {
    stubState.openPreviewCalls.push(path);
    const warnings = path.toLowerCase().endsWith('.rw2')
      ? ['developed without lens correction: the lens is not in the database']
      : [];
    return {
      session_id: 'stub_session_1',
      source_sha256: 'stub_source_sha256_e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855',
      drag: [DRAG_WIDTH, DRAG_HEIGHT],
      settle: [SETTLE_WIDTH, SETTLE_HEIGHT],
      full_width: 6000,
      full_height: 4000,
      settle_width: SETTLE_WIDTH,
      settle_height: SETTLE_HEIGHT,
      orientation: stubState.orientation,
      read_only: stubState.readOnly,
      warnings,
    };
  }

  async listEditFolder(folder: string): Promise<EditableEntryDto[]> {
    if (folder.includes('/Volumes/Photos')) {
      return [
        { name: 'sample.jpg', edited: false },
        { name: 'second.jpg', edited: true },
        { name: 'third.tif', edited: false },
      ];
    }
    return [];
  }

  async editThumbnail(_folder: string, name: string): Promise<Uint8Array> {
    stubState.activeThumbnailRequests++;
    stubState.thumbnailRequests.push(name);
    if (stubState.activeThumbnailRequests > stubState.maxConcurrentThumbnailRequests) {
      stubState.maxConcurrentThumbnailRequests = stubState.activeThumbnailRequests;
    }

    const delay = stubState.thumbnailDelayMs;
    if (delay > 0) {
      await new Promise((resolve) => setTimeout(resolve, delay));
    }

    stubState.activeThumbnailRequests--;
    return VALID_JPEG_64_BYTES;
  }

  async renderPreview(
    sessionId: string,
    recipe: AdjustmentRecipe,
    stage: PreviewStage = 'Drag',
  ): Promise<{ width: number; height: number; pixels: Uint8ClampedArray; orientation: number }> {
    stubState.rendersIssued += 1;
    stubState.renders.push({
      recipe: { ...recipe },
      stage,
      time: performance.now(),
    });

    // Simulated core delay: 8.3 ms for drag, 35.0 ms for settle (from ED-4 measurements)
    const delay =
      stubState.customDelay !== null
        ? stubState.customDelay
        : stage === 'Settle'
          ? 35.0
          : 8.3;

    if (delay > 0) {
      await new Promise((resolve) => setTimeout(resolve, delay));
    }

    const isFull = stage === 'Full';
    const isSettle = stage === 'Settle';
    const isLightDrag = stage === 'Drag' && dragUsesLightProxy(recipe);
    const isSwapped = [5, 6, 7, 8].includes(stubState.orientation);
    let baseW = isFull
      ? 6000
      : isSettle
        ? SETTLE_WIDTH
        : isLightDrag
          ? DRAG_LIGHT_WIDTH
          : DRAG_WIDTH;
    let baseH = isFull
      ? 4000
      : isSettle
        ? SETTLE_HEIGHT
        : isLightDrag
          ? DRAG_LIGHT_HEIGHT
          : DRAG_HEIGHT;

    // In ED-13: Backend bakes orientation whenever geometry is present (not only when non-identity)
    const hasGeom = recipe.geometry !== null && recipe.geometry !== undefined;
    const exifSwaps = [5, 6, 7, 8].includes(stubState.orientation);
    const userSwaps = ((recipe.geometry?.rotate ?? 0) % 360 + 360) % 180 !== 0;
    const uprightSwapped = hasGeom ? (exifSwaps !== userSwaps) : false;

    if (uprightSwapped) {
      const tmp = baseW;
      baseW = baseH;
      baseH = tmp;
    }

    let width = baseW;
    let height = baseH;

    if (recipe.geometry?.crop) {
      width = Math.max(16, Math.round(baseW * recipe.geometry.crop.width));
      height = Math.max(16, Math.round(baseH * recipe.geometry.crop.height));
    }

    const pixelCount = width * height;
    let buf: Uint8ClampedArray;
    if (isSettle && width === SETTLE_WIDTH && height === SETTLE_HEIGHT) {
      buf = settleBuffer;
    } else if (isLightDrag && width === DRAG_LIGHT_WIDTH && height === DRAG_LIGHT_HEIGHT) {
      buf = dragLightBuffer;
    } else if (!isFull && !isSettle && !isLightDrag && width === DRAG_WIDTH && height === DRAG_HEIGHT) {
      buf = dragBuffer;
    } else {
      buf = new Uint8ClampedArray(pixelCount * 4);
      buf.fill(128);
      for (let i = 3; i < buf.length; i += 4) {
        buf[i] = 255;
      }
    }

    // Marked pixel at (0, 0) is RED (255, 0, 0, 255) for orientation corner testing
    buf[0] = 255;
    buf[1] = 0;
    buf[2] = 0;
    buf[3] = 255;

    // Encode exposure into pixel (1, 0) for test verification of latest-wins
    const exposureVal = Math.min(
      255,
      Math.max(0, Math.round(128 + (recipe.exposure ?? 0) * 20)),
    );
    buf[4] = exposureVal;
    buf[5] = 128;
    buf[6] = 128;
    buf[7] = 255;

    let histogram: StubHistogram;
    const isSharedBuf = buf === settleBuffer || buf === dragBuffer || buf === dragLightBuffer;
    if (stubState.pattern === 'clipping') {
      // Left quarter black, right quarter white, markers kept.
      const q = Math.floor(width / 4);
      for (let y = 0; y < height; y++) {
        for (let x = 0; x < width; x++) {
          if (y === 0 && x < 2) continue;
          const v = x < q ? 0 : x >= width - q ? 255 : 118;
          const i = (y * width + x) * 4;
          buf[i] = v;
          buf[i + 1] = v;
          buf[i + 2] = v;
        }
      }
      histogram = countHistogram(buf, pixelCount);
    } else {
      if (isSharedBuf) {
        // Undo a clipping pattern a previous frame left in a shared buffer.
        if (buf[(pixelCount - 1) * 4] !== 118) {
          for (let i = 8; i < buf.length; i += 4) {
            buf[i] = 118;
            buf[i + 1] = 118;
            buf[i + 2] = 118;
          }
        }
      }
      histogram = uniformHistogram(pixelCount, isSharedBuf ? 118 : 128, [
        [255, 0, 0],
        [exposureVal, 128, 128],
      ]);
    }

    const deliveredOrientation = hasGeom ? 1 : stubState.orientation;
    // Core sends the frame's map to the stored frame; the stub models the plain cases.
    const crop = recipe.geometry?.crop;
    const toStored: [number, number, number, number, number, number] =
      stubState.toStoredOverride ??
      (uprightSwapped
        ? crop
          ? [0, -crop.height, crop.y + crop.height, crop.width, 0, crop.x]
          : [0, -1, 1, 1, 0, 0]
        : crop
          ? [crop.width, 0, crop.x, 0, crop.height, crop.y]
          : [1, 0, 0, 0, 1, 0]);
    return { width, height, pixels: buf, orientation: deliveredOrientation, histogram, toStored };
  }

  /** A disc or band of full coverage, in frame coordinates through the identity map. */
  async renderMaskCoverage(
    _sessionId: string,
    recipe: AdjustmentRecipe,
    maskId: string,
    stage: PreviewStage = 'Drag',
  ): Promise<{ width: number; height: number; coverage: Uint8Array }> {
    stubState.maskCoverageRequests.push({ maskId, stage });
    const m = recipe.masks?.find((x) => x.id === maskId);
    if (!m) throw new Error(`No mask ${maskId} in this recipe`);
    const isLightDrag = stage === 'Drag' && dragUsesLightProxy(recipe);
    let width =
      stage === 'Full'
        ? 6000
        : stage === 'Settle'
          ? SETTLE_WIDTH
          : isLightDrag
            ? DRAG_LIGHT_WIDTH
            : DRAG_WIDTH;
    let height =
      stage === 'Full'
        ? 4000
        : stage === 'Settle'
          ? SETTLE_HEIGHT
          : isLightDrag
            ? DRAG_LIGHT_HEIGHT
            : DRAG_HEIGHT;
    if (recipe.geometry?.crop) {
      width = Math.max(16, Math.round(width * recipe.geometry.crop.width));
      height = Math.max(16, Math.round(height * recipe.geometry.crop.height));
    }
    const coverage = new Uint8Array(width * height);
    const long = Math.max(width, height);

    function evalShape(kind: any, u: number, v: number): number {
      if (kind.type === 'auto' || kind.type === 'object') {
        return u < 0.5 ? 1.0 : 0.0;
      }
      if (kind.type === 'linear') {
        const midY = (kind.start[1] + kind.end[1]) / 2;
        return v <= midY ? 1.0 : 0.0;
      }
      if (kind.type === 'radial') {
        const dx = ((u - kind.center[0]) * width) / long;
        const dy = ((v - kind.center[1]) * height) / long;
        return Math.hypot(dx / kind.radius_x, dy / kind.radius_y) <= 1 ? 1.0 : 0.0;
      }
      if (kind.type === 'luminance_range') {
        const low = kind.low ?? 0.0;
        const high = kind.high ?? 1.0;
        return u >= low && u <= high ? 1.0 : 0.0;
      }
      if (kind.type === 'colour_range') {
        const rng = (kind.range ?? 50) / 100;
        return u >= 0.5 - rng / 2 && u <= 0.5 + rng / 2 ? 1.0 : 0.0;
      }
      return 1.0;
    }

    if (m.kind.type === 'brush') {
      // Discs around the stroke points, filled directly: a per-pixel test against every
      // point is far too slow for a stub asked for coverage on every frame.
      for (const st of m.strokes ?? []) {
        if (st.erase) continue;
        const r = st.radius * long;
        for (const [pu, pv] of st.points) {
          const [cx, cy] = [pu * width, pv * height];
          for (let y = Math.max(0, Math.floor(cy - r)); y < Math.min(height, Math.ceil(cy + r)); y++) {
            for (let x = Math.max(0, Math.floor(cx - r)); x < Math.min(width, Math.ceil(cx + r)); x++) {
              if (Math.hypot(x + 0.5 - cx, y + 0.5 - cy) <= r) coverage[y * width + x] = 255;
            }
          }
        }
      }
      if (m.invert) {
        for (let i = 0; i < coverage.length; i++) coverage[i] = 255 - coverage[i];
      }
    } else {
      for (let y = 0; y < height; y++) {
        const v = (y + 0.5) / height;
        for (let x = 0; x < width; x++) {
          const u = (x + 0.5) / width;
          let cov = evalShape(m.kind, u, v);
          if (m.invert) cov = 1.0 - cov;
          coverage[y * width + x] = Math.round(cov * 255);
        }
      }
    }

    for (const comp of m.components ?? []) {
      for (let y = 0; y < height; y++) {
        const v = (y + 0.5) / height;
        const row = y * width;
        for (let x = 0; x < width; x++) {
          const u = (x + 0.5) / width;
          let compCov = evalShape(comp.kind, u, v);
          if (comp.invert) compCov = 1.0 - compCov;
          const idx = row + x;
          let cur = coverage[idx] / 255.0;
          if (comp.op === 'add') {
            cur = Math.max(cur, compCov);
          } else if (comp.op === 'subtract') {
            cur = cur * (1.0 - compCov);
          } else if (comp.op === 'intersect') {
            cur = cur * compCov;
          }
          coverage[idx] = Math.round(cur * 255);
        }
      }
    }

    return { width, height, coverage };
  }

  async autoMaskModels(): Promise<Array<{ target: string; name: string; present: boolean; bytes: number }>> {
    return [
      { target: 'subject', name: 'BiRefNet (MIT), 973 MB', present: !!stubState.modelsPresent.subject, bytes: 972666916 },
      { target: 'people', name: 'BiRefNet portrait (MIT), 973 MB', present: !!stubState.modelsPresent.people, bytes: 972666916 },
      { target: 'sky', name: 'U²-Net sky segmentation (MIT), 176 MB', present: !!stubState.modelsPresent.sky, bytes: 175997079 },
    ];
  }

  async downloadMaskModel(target: string): Promise<string> {
    stubState.downloads.push(target);
    return `job_model_${target}_${stubState.downloads.length}`;
  }

  async objectModelStatus(): Promise<{ name: string; present: boolean; bytes: number }> {
    return {
      name: 'MobileSAM (Apache-2.0 / MIT), 45 MB',
      present: stubState.objectModelPresent,
      bytes: 44653652,
    };
  }

  async downloadObjectModel(): Promise<string> {
    stubState.downloads.push('object');
    return `job_model_object_${stubState.downloads.length}`;
  }

  async selectObject(
    sessionId: string,
    clicks: Array<{ u: number; v: number; add: boolean }>,
  ): Promise<{ width: number; height: number; png: string; model_sha256: string }> {
    stubState.selectObjectCalls.push({ sessionId, clicks: JSON.parse(JSON.stringify(clicks)) });
    if (stubState.selectObjectHold) {
      await stubState.selectObjectHold;
    }
    if (stubState.selectObjectDelay > 0) {
      await new Promise((r) => setTimeout(r, stubState.selectObjectDelay));
    }
    if (!stubState.objectModelPresent) {
      throw new Error('the MobileSAM (Apache-2.0 / MIT), 45 MB model is not downloaded');
    }
    if (stubState.selectObjectFails) {
      throw new Error(stubState.selectObjectFails);
    }
    const count = clicks.length;
    return {
      width: 1024,
      height: 683,
      png: `stub-object-raster-${count}-clicks`,
      model_sha256: '8976b90a87ba50a6a72217a5ff994f7d25ce16f2229fcc1ed259e1294c622ffe',
    };
  }

  async cancelJob(id: string): Promise<boolean> {
    stubState.cancelledJobs.push(id);
    return true;
  }

  /** A download job: running, then completed (the model is then present) unless cancelled. */
  async watchJob(
    id: string,
    onEvent: (event: { id: string; kind: string; state: string; progress: number; total: number; message: string; terminal: boolean }) => void,
    signal?: AbortSignal,
  ): Promise<void> {
    const target = id.split('_')[2];
    onEvent({ id, kind: 'download_mask_model', state: 'running', progress: 1, total: 2, message: 'Downloading the model', terminal: false });
    await new Promise<void>((resolve) => {
      const timer = setTimeout(resolve, 300);
      signal?.addEventListener('abort', () => {
        clearTimeout(timer);
        resolve();
      });
    });
    if (stubState.cancelledJobs.includes(id)) {
      onEvent({ id, kind: 'download_mask_model', state: 'cancelled', progress: 1, total: 2, message: 'the download was cancelled', terminal: true });
      return;
    }
    if (target === 'object') {
      stubState.objectModelPresent = true;
    } else {
      stubState.modelsPresent[target] = true;
    }
    onEvent({ id, kind: 'download_mask_model', state: 'completed', progress: 2, total: 2, message: 'Downloaded', terminal: true });
  }

  async makeAutoMask(_sessionId: string, target: string): Promise<{ width: number; height: number; png: string; model_sha256: string }> {
    stubState.autoMaskCalls.push(target);
    await new Promise((r) => setTimeout(r, stubState.autoMaskDelay));
    if (!stubState.modelsPresent[target]) throw new Error(`the ${target} model is not downloaded`);
    if (stubState.autoMaskFails) throw new Error(stubState.autoMaskFails);
    return { width: 4, height: 3, png: `stub-${target}`, model_sha256: `sha-${target}` };
  }

  async closePreview(_sessionId: string): Promise<void> {}

  async whiteBalanceAt(sessionId: string, x: number, y: number): Promise<WhiteBalancePick> {
    stubState.whiteBalanceCalls.push({ sessionId, x, y });
    if (stubState.whiteBalanceError) {
      throw new Error(stubState.whiteBalanceError);
    }
    if (x < 0 || x > 1 || y < 0 || y > 1) {
      throw new Error(`Sample point (${x.toFixed(3)}, ${y.toFixed(3)}) is outside stored frame bounds 0.0..=1.0`);
    }
    return stubState.whiteBalanceResult ?? { temperature: 12, tint: -4, clamped: false };
  }

  async colourAt(sessionId: string, x: number, y: number): Promise<PickedColour> {
    stubState.colourAtCalls.push({ sessionId, x, y });
    if (stubState.colourAtError) {
      throw new Error(stubState.colourAtError);
    }
    if (x < 0 || x > 1 || y < 0 || y > 1) {
      throw new Error(`Sample point (${x.toFixed(3)}, ${y.toFixed(3)}) is outside stored frame bounds 0.0..=1.0`);
    }
    return stubState.colourAtResult ?? { hue: 35.0, chroma: 0.15, lightness: 0.6 };
  }

  async autoTone(sessionId: string): Promise<AutoTone> {
    stubState.autoToneCalls.push(sessionId);
    if (stubState.autoToneError) {
      throw new Error(stubState.autoToneError);
    }
    return stubState.autoToneResult ?? { exposure: 0.35, whites: 15.0, blacks: -8.0 };
  }

  async loadRecipe(path: string): Promise<AdjustmentRecipe | null> {
    if (path.includes('v2_edits')) {
      return {
        version: 2,
        source_sha256: 'sha_v2',
        exposure: 0.5,
        temperature: -10,
        tint: 5,
        highlights: -15,
        shadows: 15,
        contrast: 10,
        saturation: 5,
        vibrance: -5,
        whites: 25,
        blacks: -35,
        brightness: 20,
        hue: 45,
        lut: null,
        lut_intensity: 1.0,
        curves: {
          luma: [
            { x: 0, y: 0 },
            { x: 0.25, y: 0.18 },
            { x: 0.75, y: 0.82 },
            { x: 1, y: 1 },
          ],
          red: [
            { x: 0, y: 0 },
            { x: 0.5, y: 0.55 },
            { x: 1, y: 1 },
          ],
          green: [
            { x: 0, y: 0 },
            { x: 1, y: 1 },
          ],
          blue: [
            { x: 0, y: 0 },
            { x: 0.5, y: 0.45 },
            { x: 1, y: 1 },
          ],
        },
        hsl: {
          red: { hue: 15, saturation: 20, luminance: -10 },
          orange: { hue: 0, saturation: 0, luminance: 0 },
          yellow: { hue: 0, saturation: 0, luminance: 0 },
          green: { hue: 0, saturation: 0, luminance: 0 },
          aqua: { hue: 0, saturation: 0, luminance: 0 },
          blue: { hue: -25, saturation: 40, luminance: 15 },
          purple: { hue: 0, saturation: 0, luminance: 0 },
          magenta: { hue: 0, saturation: 0, luminance: 0 },
        },
        grading: {
          shadows: { hue: 210, saturation: 0.35, luminance: -0.1 },
          midtones: { hue: 45, saturation: 0.2, luminance: 0.05 },
          highlights: { hue: 35, saturation: 0.4, luminance: 0.15 },
          global: { hue: 0, saturation: 0, luminance: 0 },
          blending: 60,
          balance: -15,
        },
        geometry: {
          crop: { x: 0.1, y: 0.1, width: 0.8, height: 0.6 },
          rotate: 90,
          straighten: 3.5,
          flip_h: false,
          flip_v: false,
          aspect: '4:3',
        },
        vignette: {
          amount: -45,
          midpoint: 40,
          roundness: 20,
          feather: 65,
        },
        grain: {
          amount: 35,
          size: 40,
          roughness: 60,
        },
        looks: {
          glow_amount: 30,
          glow_threshold: 65,
          glow_radius: 25,
          halation_amount: 20,
          halation_threshold: 75,
          halation_radius: 15,
          tone_mapper: 'aces',
        },
      };
    }
    if (path.includes('existing_edits')) {
      return {
        version: 1,
        source_sha256: 'sha_existing',
        exposure: 1.5,
        temperature: -20,
        tint: 10,
        highlights: -30,
        shadows: 20,
        contrast: 15,
        saturation: 5,
        vibrance: 12,
        lut: null,
        lut_intensity: 1.0,
      };
    }
    if (path.includes('crop_test')) {
      return {
        version: 2,
        source_sha256: 'sha_crop_test',
        exposure: 0,
        temperature: 0,
        tint: 0,
        highlights: 0,
        shadows: 0,
        contrast: 0,
        saturation: 0,
        vibrance: 0,
        whites: 0,
        blacks: 0,
        brightness: 0,
        hue: 0,
        lut: null,
        lut_intensity: 1.0,
        geometry: {
          crop: { x: 0, y: 0, width: 0.4, height: 0.4 },
          rotate: 0,
          straighten: 0,
          flip_h: false,
          flip_v: false,
          aspect: 'free',
        },
      };
    }
    if (path.includes('corrupted_sidecar')) {
      throw new Error('Syntax error: invalid JSON in sidecar');
    }
    if (stubState.recipesByPath && stubState.recipesByPath[path] !== undefined) {
      return stubState.recipesByPath[path]
        ? JSON.parse(JSON.stringify(stubState.recipesByPath[path]))
        : null;
    }
    return null;
  }

  async saveRecipe(path: string, recipe: AdjustmentRecipe): Promise<string> {
    if (stubState.readOnly) {
      throw new Error('Card media is read-only (G5). Copy files to a working folder to save edits.');
    }
    const cloned = JSON.parse(JSON.stringify(recipe));
    if (cloned.detail && isIdentityDetail(cloned.detail)) {
      delete cloned.detail;
    }
    stubState.lastSavedRecipe = cloned;
    stubState.saveCalls.push({ path, recipe: cloned });
    return `${path}.photoedit`;
  }

  async exportEditedImage(
    path: string,
    recipe: AdjustmentRecipe,
    outDir: string,
    options?: ExportOptions,
  ): Promise<ExportResult> {
    if (outDir.includes('Publishing')) {
      throw new Error('Refused: cannot export directly to Publishing folder (MV-16.7)');
    }
    if (outDir.includes('Card') || outDir.includes('DCIM')) {
      throw new Error('Card media is read-only (G5)');
    }

    if (stubState.refuseTemplate) {
      throw new Error('Refused: export template resulted in an empty filename or only dots');
    }

    if (options?.name_template !== undefined && options?.name_template !== null) {
      const tmpl = options.name_template.trim();
      if (tmpl === '' || tmpl.replace(/\./g, '') === '' || tmpl.includes('invalid') || tmpl.includes('refuse')) {
        throw new Error('Refused: export template resulted in an empty filename or only dots');
      }
    }

    const startTime = Date.now();
    if (stubState.activeExports > 0) {
      stubState.overlappingExportsDetected = true;
    }
    stubState.activeExports++;

    if (stubState.exportDelay > 0) {
      await new Promise((r) => setTimeout(r, stubState.exportDelay));
    }

    stubState.activeExports--;
    const endTime = Date.now();

    const cloned = JSON.parse(JSON.stringify(recipe));
    const clonedOpts = options ? JSON.parse(JSON.stringify(options)) : undefined;
    stubState.exportCalls.push({
      path,
      recipe: cloned,
      outDir,
      startTime,
      endTime,
      options: clonedOpts,
    });

    const vName = recipe.version_name ?? null;
    const lookupKey = vName ?? '__main__';
    if (stubState.exportFailureMap && stubState.exportFailureMap[lookupKey]) {
      throw new Error(stubState.exportFailureMap[lookupKey]);
    }

    const slug = recipe.version_name ? `_edit_${recipe.version_name.replace(/[^a-zA-Z0-9]/g, '-')}` : '_edit';
    return {
      path: `${outDir}/IMG_0001${slug}.jpg`,
      metadata_skipped: null,
    };
  }

  async listPresets(): Promise<{ presets: { name: string }[]; errors: { name: string; error: string }[] }> {
    return {
      presets: [...stubState.presets.keys()].sort().map((name) => ({ name })),
      errors: [...stubState.presetErrors],
    };
  }

  async loadPreset(name: string): Promise<AdjustmentRecipe> {
    const r = stubState.presets.get(name);
    if (!r) throw new Error(`No preset called ${name}.`);
    return JSON.parse(JSON.stringify(r));
  }

  async savePreset(name: string, recipe: AdjustmentRecipe, overwrite = false): Promise<void> {
    if (!name.trim()) throw new Error('A preset name cannot be empty.');
    if (name.includes('/')) throw new Error("A preset name cannot contain '/', '\\', ':', or control characters.");
    if (stubState.presets.has(name) && !overwrite) throw new Error(`A preset called ${name} already exists.`);
    // As core does: a preset keeps the look, not the photograph's hash or framing.
    const saved = { ...JSON.parse(JSON.stringify(recipe)), source_sha256: '', geometry: null };
    stubState.presets.set(name, saved);
  }

  async renamePreset(from: string, to: string): Promise<void> {
    const r = stubState.presets.get(from);
    if (!r) throw new Error(`No preset called ${from}.`);
    if (stubState.presets.has(to)) throw new Error(`A preset called ${to} already exists.`);
    stubState.presets.delete(from);
    stubState.presets.set(to, r);
  }

  async deletePreset(name: string): Promise<void> {
    if (!stubState.presets.delete(name)) throw new Error(`No preset called ${name}.`);
  }

  async listLuts(): Promise<LutLibraryList> {
    return {
      luts: [
        { name: 'Provia_Standard', sha256: 'sha_provia_123', format: 'cube' },
        { name: 'Velvia_Vivid', sha256: 'sha_velvia_456', format: '3dl' },
        { name: 'Astia_Soft', sha256: 'sha_astia_789', format: 'png' },
      ],
      errors: [
        { name: 'corrupted_vintage.cube', error: 'Syntax error at line 42: unknown token' },
      ],
    };
  }

  async importLut(path: string): Promise<LutEntry> {
    const filename = path.split('/').pop() ?? 'imported.cube';
    return {
      name: filename,
      sha256: 'sha_imported_999',
      format: 'cube',
    };
  }

  async listBuiltinLooks(): Promise<BuiltinLookInfo[]> {
    return BUILTIN_LOOKS;
  }

  async listFilmLooks(): Promise<BuiltinLookInfo[]> {
    return FILM_LOOKS;
  }

  async ensureLookLut(lookId: string): Promise<LutRef> {
    stubState.ensureLookLutCalls.push(lookId);
    if (lookId.startsWith('builtin:')) {
      const builtin = BUILTIN_LOOKS.find((b) => b.id === lookId);
      const name = builtin ? builtin.library_file_name : `${lookId}.cube`;
      return {
        name,
        sha256: `sha_${lookId.replace(/[^a-zA-Z0-9]/g, '_')}`,
      };
    }
    if (lookId.startsWith('film:')) {
      const film = FILM_LOOKS.find((f) => f.id === lookId);
      const name = film ? film.library_file_name : `${lookId}.cube`;
      return {
        name,
        sha256: `sha_${lookId.replace(/[^a-zA-Z0-9]/g, '_')}`,
      };
    }
    return {
      name: `${lookId}.cube`,
      sha256: `sha_${lookId}`,
    };
  }
}

const BUILTIN_LOOKS: BuiltinLookInfo[] = [
  { id: 'builtin:fujifilm-classic-chrome', name: 'Classic Chrome', maker: 'Fujifilm', library_file_name: 'Builtin - Fujifilm Classic Chrome.cube' },
  { id: 'builtin:fujifilm-eterna', name: 'Eterna', maker: 'Fujifilm', library_file_name: 'Builtin - Fujifilm Eterna.cube' },
  { id: 'builtin:fujifilm-pro-neg-high', name: 'Pro Neg High', maker: 'Fujifilm', library_file_name: 'Builtin - Fujifilm Pro Neg High.cube' },
  { id: 'builtin:fujifilm-pro-neg-std', name: 'Pro Neg Std', maker: 'Fujifilm', library_file_name: 'Builtin - Fujifilm Pro Neg Std.cube' },
  { id: 'builtin:fujifilm-provia', name: 'Provia', maker: 'Fujifilm', library_file_name: 'Builtin - Fujifilm Provia.cube' },
  { id: 'builtin:ricoh-bleach-bypass', name: 'Bleach Bypass', maker: 'Ricoh', library_file_name: 'Builtin - Ricoh Bleach Bypass.cube' },
  { id: 'builtin:ricoh-negative-film', name: 'Negative Film', maker: 'Ricoh', library_file_name: 'Builtin - Ricoh Negative Film.cube' },
  { id: 'builtin:ricoh-positive-film', name: 'Positive Film', maker: 'Ricoh', library_file_name: 'Builtin - Ricoh Positive Film.cube' },
  { id: 'builtin:ricoh-retro', name: 'Retro', maker: 'Ricoh', library_file_name: 'Builtin - Ricoh Retro.cube' },
  { id: 'builtin:ricoh-standard', name: 'Standard', maker: 'Ricoh', library_file_name: 'Builtin - Ricoh Standard.cube' },
  { id: 'builtin:ricoh-vivid', name: 'Vivid', maker: 'Ricoh', library_file_name: 'Builtin - Ricoh Vivid.cube' },
  { id: 'builtin:ricoh-cross-processing', name: 'Cross Processing', maker: 'Ricoh', library_file_name: 'Builtin - Ricoh Cross Processing.cube' },
];

const FILM_LOOKS: BuiltinLookInfo[] = [
  { id: 'film:kodak_portra_160', name: 'Kodak Portra 160', maker: 'Kodak', library_file_name: 'Kodak Portra 160 (spektrafilm v3).cube' },
  { id: 'film:kodak_portra_400', name: 'Kodak Portra 400', maker: 'Kodak', library_file_name: 'Kodak Portra 400 (spektrafilm v3).cube' },
  { id: 'film:kodak_portra_800', name: 'Kodak Portra 800', maker: 'Kodak', library_file_name: 'Kodak Portra 800 (spektrafilm v3).cube' },
  { id: 'film:kodak_ektar_100', name: 'Kodak Ektar 100', maker: 'Kodak', library_file_name: 'Kodak Ektar 100 (spektrafilm v3).cube' },
  { id: 'film:kodak_gold_200', name: 'Kodak Gold 200', maker: 'Kodak', library_file_name: 'Kodak Gold 200 (spektrafilm v3).cube' },
  { id: 'film:kodak_ultramax_400', name: 'Kodak Ultramax 400', maker: 'Kodak', library_file_name: 'Kodak Ultramax 400 (spektrafilm v3).cube' },
  { id: 'film:kodak_ektachrome_100', name: 'Kodak Ektachrome 100', maker: 'Kodak', library_file_name: 'Kodak Ektachrome 100 (spektrafilm v3).cube' },
  { id: 'film:kodak_kodachrome_64', name: 'Kodak Kodachrome 64', maker: 'Kodak', library_file_name: 'Kodak Kodachrome 64 (spektrafilm v3).cube' },
  { id: 'film:kodak_vision3_50d', name: 'Kodak Vision3 50D', maker: 'Kodak', library_file_name: 'Kodak Vision3 50D (spektrafilm v3).cube' },
  { id: 'film:kodak_vision3_200t', name: 'Kodak Vision3 200T', maker: 'Kodak', tungsten: true, library_file_name: 'Kodak Vision3 200T neutral (spektrafilm v3).cube' },
  { id: 'film:kodak_vision3_250d', name: 'Kodak Vision3 250D', maker: 'Kodak', library_file_name: 'Kodak Vision3 250D (spektrafilm v3).cube' },
  { id: 'film:kodak_vision3_500t', name: 'Kodak Vision3 500T', maker: 'Kodak', tungsten: true, library_file_name: 'Kodak Vision3 500T neutral (spektrafilm v3).cube' },
  { id: 'film:kodak_verita_200d', name: 'Kodak Verita 200D', maker: 'Kodak', library_file_name: 'Kodak Verita 200D (spektrafilm v3).cube' },
  { id: 'film:fujifilm_c200', name: 'Fujifilm C200', maker: 'Fujifilm', library_file_name: 'Fujifilm C200 (spektrafilm v3).cube' },
  { id: 'film:fujifilm_pro_400h', name: 'Fujifilm Pro 400H', maker: 'Fujifilm', library_file_name: 'Fujifilm Pro 400H (spektrafilm v3).cube' },
  { id: 'film:fujifilm_xtra_400', name: 'Fujifilm X-Tra 400', maker: 'Fujifilm', library_file_name: 'Fujifilm X-Tra 400 (spektrafilm v3).cube' },
  { id: 'film:fujifilm_provia_100f', name: 'Fujifilm Provia 100F', maker: 'Fujifilm', library_file_name: 'Fujifilm Provia 100F (spektrafilm v3).cube' },
  { id: 'film:fujifilm_velvia_100', name: 'Fujifilm Velvia 100', maker: 'Fujifilm', library_file_name: 'Fujifilm Velvia 100 (spektrafilm v3).cube' },
];

export const api = new StubDesktopApiClient();
export const desktop = api;

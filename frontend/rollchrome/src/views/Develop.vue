<script setup lang="ts">
/**
 * Develop view (RP-1): RAW folder development with built-in film simulations.
 *
 * - Folder: PathField, lists RAWs. Empty folder explains itself.
 * - Photographs: thumbnail grid with name and assigned look.
 *   Thumbnails load sequentially (one at a time, zero overlap).
 * - Selection: Click selects one, Cmd-click toggles, Shift-click selects range, Select all.
 * - Look: Picker grouped Neutral (Apple / Rollchrome / Skip), Kodak film, Fujifilm film,
 *   Fujifilm, Ricoh, My LUTs. Choosing a look assigns it to the current selection only.
 * - Exposure: AdjustmentSlider (-4 to +4 EV) applied to the selection.
 * - Preview: Shows most recently clicked photograph at its assigned look and exposure.
 *   Latest-wins rendering discipline (stale responses discarded).
 * - Output: JPEG (quality 1-100, default 95), 16-bit ProPhoto RGB TIFF, or both (DV-7), into
 *   <folder>/Developed or a chosen folder, at full size or downscaled to a long edge.
 * - "Neutral (Apple)" develops with Apple's RAW engine (sent as `neutral`, default);
 *   "Neutral (Rollchrome)" develops with Rollchrome's neutral (`neutral-rollchrome`);
 *   "Skip" leaves a photograph out (DV-7).
 * - Run: Dry-run lock discipline. Run disabled until reviewed dry run exists for exact settings.
 *   Any change invalidates the dry run. Skipped items listed with reasons. JobProgress with cancel.
 * - State persistence: Module-level state preserves folder, assignments, and selection across tab switches.
 */
import { computed, inject, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue';
import type { BrowserEntry } from '@phototools/shared';
import type {
  BuiltinLookInfo,
  FilmGroup,
  DevelopItem,
  DevelopOutput,
  DevelopPlan,
  Grain,
  LutLibraryList,
  NeutralDefaults,
  OutputFormat,
  PreviewHistogram,
} from '@host/api';
import { desktop } from '@host/api';
import AdjustmentSlider from '../components/AdjustmentSlider.vue';
import CollapsibleSection from '../components/CollapsibleSection.vue';
import Filmstrip, { type FilmstripItem } from '../components/Filmstrip.vue';
import Histogram, { type HistogramMode } from '../components/Histogram.vue';
import JobProgress from '@ui/components/JobProgress.vue';
import PathField from '@ui/components/PathField.vue';
import SegmentedControl, { type SegmentedOption } from '@ui/components/SegmentedControl.vue';
import { useRoots } from '@ui/useRoots';
import { STATUS_STRIP } from '../statusStrip';

// ---------------------------------------------------------------------------
// Module-level state: survives tab switching / view unmounting (RP-1)
// ---------------------------------------------------------------------------

import {
  moduleFolder,
  moduleAssignments,
  moduleSelection,
  moduleLastClicked,
  moduleFormat,
  moduleOutput,
  moduleScope,
  moduleInspectorTab,
  moduleHistogramMode,
  moduleJobId,
  moduleIsDeveloping,
  NEUTRAL_LOOK,
  NEUTRAL_ROLLCHROME_LOOK,
} from '../developState';

// ---------------------------------------------------------------------------
// Component instance state
// ---------------------------------------------------------------------------

const { roots, failure: rootsError } = useRoots();
const listRoots = (p: string): Promise<BrowserEntry[]> => desktop.list(p);

// UI controls
const folder = ref(moduleFolder.value);
const photos = ref<string[]>([]);
const isFolderLoading = ref(false);
const folderError = ref<string | null>(null);
const isChangingFolder = ref(false);
const isMounted = ref(false);
const hasTopbarContext = ref(false);
const folderBarRef = ref<HTMLElement | null>(null);

const isFolderOpen = computed(
  () => folder.value.trim().length > 0 && !isFolderLoading.value && photos.value.length > 0,
);
const showFolderRow = computed(() => !isFolderOpen.value || isChangingFolder.value);
const hasFolderStatus = computed(
  () => Boolean(folderError.value) || (!isFolderLoading.value && Boolean(folder.value.trim()) && photos.value.length === 0),
);
const folderChipLabel = computed(() => {
  const trimmed = folder.value.trim().replace(/\/+$/, '');
  if (!trimmed) return '';
  const parts = trimmed.split('/');
  return parts[parts.length - 1] || trimmed;
});

async function openChangeFolder() {
  isChangingFolder.value = true;
  await nextTick();
  const input = folderBarRef.value?.querySelector<HTMLInputElement>('input[type="text"]');
  if (input) {
    input.focus();
    input.select();
  }
}

function onFolderFieldEscape(e: KeyboardEvent) {
  if (!isFolderOpen.value || !isChangingFolder.value) return;
  if (folderBarRef.value?.querySelector('.path-field__popover')) return;
  e.stopPropagation();
  isChangingFolder.value = false;
}

// Thumbnails
const thumbnailUrls = ref<Record<string, string>>({});
const thumbnailErrors = ref<Record<string, string>>({});
let thumbnailToken = 0;

// Selection
const selection = ref<string[]>([...moduleSelection.value]);
const lastClicked = ref<string | null>(moduleLastClicked.value);

// Scope: All photographs vs Selected only (RP-1 review item 5)
const scope = ref<'all' | 'selected'>(moduleScope.value);
watch(scope, (s) => {
  moduleScope.value = s;
});

// Inspector tabs (QL-3b)
const INSPECTOR_TABS: SegmentedOption[] = [
  { value: 'look', label: 'Look' },
  { value: 'light', label: 'Light' },
  { value: 'output', label: 'Output' },
];
const inspectorTab = computed<'look' | 'light' | 'output'>({
  get: () => moduleInspectorTab.value,
  set: (tab) => {
    moduleInspectorTab.value = tab;
  },
});
const STORAGE_KEY_HISTOGRAM_VISIBLE = 'rollchrome.develop.histogramVisible';

function loadHistogramVisible(): boolean {
  try {
    const raw = localStorage.getItem(STORAGE_KEY_HISTOGRAM_VISIBLE);
    if (raw !== null) return raw === 'true';
  } catch {
    // fallback
  }
  return true;
}

function saveHistogramVisible(visible: boolean) {
  try {
    localStorage.setItem(STORAGE_KEY_HISTOGRAM_VISIBLE, String(visible));
  } catch {
    // ignore
  }
}

const histogramMode = computed<HistogramMode>({
  get: () => moduleHistogramMode.value,
  set: (m) => {
    moduleHistogramMode.value = m;
  },
});
const histogramVisible = ref(loadHistogramVisible());

function toggleHistogramVisible() {
  histogramVisible.value = !histogramVisible.value;
  saveHistogramVisible(histogramVisible.value);
}

// Looks library
const builtinLooks = ref<BuiltinLookInfo[]>([]);
const filmLooks = ref<BuiltinLookInfo[]>([]);
const lutLibrary = ref<LutLibraryList>({ luts: [], errors: [] });

// Preview
const previewUrl = ref<string | null>(null);
const previewHistogram = ref<PreviewHistogram | null>(null);
const shotCaption = ref<string | null>(null);
const isPreviewLoading = ref(false);
const previewError = ref<string | null>(null);
let previewSeq = 0;
let shotInfoSeq = 0;

// Preview enlargement overlay (DV-17)
const isEnlarged = ref(false);
watch(previewUrl, (url) => {
  if (!url) {
    isEnlarged.value = false;
    previewHistogram.value = null;
  }
});

watch(
  [folder, lastClicked],
  async ([currentFolder, currentPhoto]) => {
    const seq = ++shotInfoSeq;
    if (!currentFolder || !currentPhoto) {
      shotCaption.value = null;
      return;
    }
    try {
      const caption = await desktop.developShotInfo(currentFolder, currentPhoto);
      if (seq === shotInfoSeq) {
        shotCaption.value = caption;
      }
    } catch {
      if (seq === shotInfoSeq) {
        shotCaption.value = null;
      }
    }
  },
  { immediate: true },
);

// Workspace sizing & divider (DV-17)
const workspaceEl = ref<HTMLElement | null>(null);
const previewDisplayEl = ref<HTMLElement | null>(null);
const previewAspectRatio = ref<number | null>(null);
const stageSize = ref<{ w: number; h: number }>({ w: 0, h: 0 });
let stageObserver: ResizeObserver | null = null;

function onPreviewImageLoad(e: Event) {
  const img = e.target as HTMLImageElement | null;
  if (img && img.naturalWidth > 0 && img.naturalHeight > 0) {
    previewAspectRatio.value = img.naturalWidth / img.naturalHeight;
  }
}

function updateStageSize() {
  const el = previewDisplayEl.value;
  if (!el) return;
  stageSize.value = { w: el.clientWidth, h: el.clientHeight };
}

watch(previewDisplayEl, (el) => {
  stageObserver?.disconnect();
  stageObserver = null;
  if (!el) return;
  updateStageSize();
  if (typeof ResizeObserver !== 'undefined') {
    stageObserver = new ResizeObserver(updateStageSize);
    stageObserver.observe(el);
  }
});

const previewFrameStyle = computed((): Record<string, string> => {
  const ar = previewAspectRatio.value;
  const { w, h } = stageSize.value;
  if (!ar || w <= 0 || h <= 0) return {};
  return w / h >= ar
    ? { height: '100%', width: 'auto', aspectRatio: String(ar) }
    : { width: '100%', height: 'auto', aspectRatio: String(ar) };
});

const MIN_SETTINGS_WIDTH = 320;
const MAX_SETTINGS_WIDTH = 560;
const DEFAULT_SETTINGS_WIDTH = 360;
const STORAGE_KEY_SETTINGS_WIDTH = 'rollchrome.develop.settingsWidth';

function loadSettingsWidth(): number {
  try {
    const raw = localStorage.getItem(STORAGE_KEY_SETTINGS_WIDTH);
    if (raw !== null) {
      const val = Number(raw);
      if (Number.isFinite(val) && val >= MIN_SETTINGS_WIDTH && val <= MAX_SETTINGS_WIDTH) {
        return Math.round(val);
      }
    }
  } catch {
    // fallback to default
  }
  return DEFAULT_SETTINGS_WIDTH;
}

function saveSettingsWidth(width: number) {
  try {
    localStorage.setItem(STORAGE_KEY_SETTINGS_WIDTH, String(Math.round(width)));
  } catch {
    // ignore
  }
}

const settingsWidth = ref<number>(loadSettingsWidth());

function clampSettingsWidth(width: number): number {
  return Math.min(MAX_SETTINGS_WIDTH, Math.max(MIN_SETTINGS_WIDTH, Math.round(width)));
}

function setSettingsWidth(width: number) {
  const clamped = clampSettingsWidth(width);
  settingsWidth.value = clamped;
  saveSettingsWidth(clamped);
}

let isDraggingDivider = false;
let dividerStartX = 0;
let dividerStartWidth = DEFAULT_SETTINGS_WIDTH;

function onDividerPointerDown(e: PointerEvent) {
  isDraggingDivider = true;
  dividerStartX = e.clientX;
  dividerStartWidth = settingsWidth.value;
  try {
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  } catch {
    // fallback
  }
}

function onDividerPointerMove(e: PointerEvent) {
  if (!isDraggingDivider) return;
  const delta = e.clientX - dividerStartX;
  // Settings column is on the right: dragging left (negative delta) widens it, dragging right narrows it
  setSettingsWidth(dividerStartWidth - delta);
}

function onDividerPointerUp(e: PointerEvent) {
  if (isDraggingDivider) {
    isDraggingDivider = false;
    try {
      (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
    } catch {
      // ignore
    }
  }
}

function onDividerKeyDown(e: KeyboardEvent) {
  if (e.key === 'ArrowLeft') {
    e.preventDefault();
    setSettingsWidth(settingsWidth.value + 40);
  } else if (e.key === 'ArrowRight') {
    e.preventDefault();
    setSettingsWidth(settingsWidth.value - 40);
  }
}

function onWindowPointerMove(e: PointerEvent) {
  if (!isDraggingDivider) return;
  const delta = e.clientX - dividerStartX;
  setSettingsWidth(dividerStartWidth - delta);
}

function onWindowPointerUp() {
  if (isDraggingDivider) {
    isDraggingDivider = false;
  }
}

function isTextInputFocused(): boolean {
  const active = document.activeElement;
  if (!active) return false;
  if ((active as HTMLElement).isContentEditable) return true;
  const tag = active.tagName.toLowerCase();
  if (tag === 'textarea' || tag === 'select') return true;
  if (tag === 'input') {
    const type = (active as HTMLInputElement).type.toLowerCase();
    return (
      type === 'text' ||
      type === 'number' ||
      type === 'search' ||
      type === 'password' ||
      type === 'email' ||
      type === 'url'
    );
  }
  return false;
}

function onWindowKeyDown(e: KeyboardEvent) {
  if (e.key === 'Escape' && isEnlarged.value) {
    isEnlarged.value = false;
    return;
  }
  if ((e.key === 'h' || e.key === 'H') && !e.metaKey && !e.ctrlKey && !e.altKey && !isTextInputFocused()) {
    e.preventDefault();
    toggleHistogramVisible();
  }
}

function onWindowResize() {
  const clamped = clampSettingsWidth(settingsWidth.value);
  if (clamped !== settingsWidth.value) {
    settingsWidth.value = clamped;
    saveSettingsWidth(clamped);
  }
}

watch(photos, () => {
  if (photos.value.length > 0) {
    nextTick(() => {
      const clamped = clampSettingsWidth(settingsWidth.value);
      if (clamped !== settingsWidth.value) {
        settingsWidth.value = clamped;
        saveSettingsWidth(clamped);
      }
    });
  }
});

interface WantedPreviewState {
  folder: string;
  name: string;
  look: string | null;
  exposure_ev: number;
  draft: boolean;
  grain: Grain;
  noise_reduction: number;
  lens_correction: boolean;
  apple_noise_reduction: number | null;
  apple_sharpness: number | null;
  temperature: number | null;
  tint: number;
  contrast: number;
  highlights: number;
  shadows: number;
  daylight_filter: boolean;
}
let previewInFlight = false;
let pendingPreviewState: WantedPreviewState | null = null;

// Output format
const outputType = ref<'jpeg' | 'tiff' | 'both'>(
  moduleFormat.value.kind === 'tiff' ? 'tiff' : moduleOutput.value.also_tiff ? 'both' : 'jpeg',
);
// DV-7: empty means "as before" for both — full size, and `Developed` beside the photographs.
// A number input's v-model gives a number once typed in, and '' when cleared.
const longEdge = ref<string | number>(moduleOutput.value.long_edge ?? '');
const outputFolder = ref<string>(moduleOutput.value.folder ?? '');

/** The assignment that means "leave this photograph out" (DV-7). */
const SKIP_LOOK = 'skip';
const jpegQuality = ref(moduleFormat.value.kind === 'jpeg' ? moduleFormat.value.quality : 95);

// Dry run & review state
interface ReviewedState {
  folder: string;
  itemsJson: string;
  formatJson: string;
}
const reviewed = ref<ReviewedState | null>(null);
const reviewedPlan = ref<DevelopPlan | null>(null);
const isPlanning = ref(false);
const planError = ref<string | null>(null);

// Job execution (RP-1 review item 4)
const jobId = ref<string | null>(moduleJobId.value);
const isDeveloping = ref(moduleIsDeveloping.value);

const strip = inject(STATUS_STRIP, null);

// The drawer opens beside the settings column, not under it: the column's action footer sits above
// the drawer so Run stays usable, and a full-width drawer would show its text through the footer.
const controlsPanelRef = ref<HTMLElement | null>(null);
let insetObserver: ResizeObserver | null = null;
function updateStripInset() {
  if (!strip || !controlsPanelRef.value) return;
  const container = document.getElementById('status-strip-details')?.parentElement;
  if (!container) return;
  const inset = container.getBoundingClientRect().right - controlsPanelRef.value.getBoundingClientRect().left;
  strip.detailsInsetRight = Math.max(0, Math.round(inset));
}
// The panel exists only once a folder is open, so the observer follows the element. Its left edge moves
// when the window or the settings divider changes the layout.
watch(controlsPanelRef, (panel) => {
  insetObserver?.disconnect();
  insetObserver = null;
  if (!strip) return;
  if (!panel || typeof ResizeObserver === 'undefined') {
    strip.detailsInsetRight = 0;
    return;
  }
  insetObserver = new ResizeObserver(updateStripInset);
  insetObserver.observe(panel);
  insetObserver.observe(document.documentElement);
  updateStripInset();
});

const isJobRunning = computed(() => Boolean(isDeveloping.value && jobId.value));
const hasDetails = computed(() => Boolean(reviewedPlan.value || planError.value || isJobRunning.value));
watch(
  hasDetails,
  (val) => {
    if (strip) {
      strip.hasDetails = val;
      if (!val) {
        strip.detailsOpen = false;
      }
    }
  },
  { immediate: true },
);

const statusLineText = computed(() => {
  if (isJobRunning.value) return null;
  if (planError.value) return 'Dry run failed';
  if (reviewedPlan.value) {
    const toDev = reviewedPlan.value.actions.length;
    const skipped = reviewedPlan.value.skipped.length;
    return `Dry run · ${toDev} to develop · ${skipped} skipped`;
  }
  return null;
});

watch(jobId, (id) => {
  moduleJobId.value = id;
});
watch(isDeveloping, (d) => {
  moduleIsDeveloping.value = d;
});

// Sync with module state and handle folder changes (RP-1 review item 2)
let lastLoadedFolder = moduleFolder.value;

watch(folder, (newFolder) => {
  const trimmed = newFolder.trim();
  if (lastLoadedFolder && trimmed !== lastLoadedFolder) {
    // Clear assignments and selection when folder changes, but not on remount
    moduleAssignments.value = {};
    moduleSelection.value = [];
    moduleLastClicked.value = null;
    selection.value = [];
    lastClicked.value = null;
    reviewed.value = null;
    reviewedPlan.value = null;
    for (const u of Object.values(thumbnailUrls.value)) {
      URL.revokeObjectURL(u);
    }
    thumbnailUrls.value = {};
    if (previewUrl.value) {
      URL.revokeObjectURL(previewUrl.value);
      previewUrl.value = null;
    }
    appleDefaultsByPhoto.value = {};
  }
  lastLoadedFolder = trimmed;
  moduleFolder.value = newFolder;
  loadFolder();
});

watch(selection, (s) => {
  moduleSelection.value = [...s];
}, { deep: true });
watch(lastClicked, (c) => {
  moduleLastClicked.value = c;
});

// Computed format
const currentFormat = computed<OutputFormat>(() => {
  if (outputType.value === 'tiff') {
    return { kind: 'tiff' };
  }
  return { kind: 'jpeg', quality: Math.round(Number(jpegQuality.value)) };
});

watch(currentFormat, (fmt) => {
  moduleFormat.value = fmt;
}, { deep: true });

const currentOutput = computed<DevelopOutput>(() => {
  const raw = String(longEdge.value ?? '').trim();
  const edge = Math.round(Number(raw));
  return {
    also_tiff: outputType.value === 'both',
    long_edge: raw !== '' && Number.isFinite(edge) && edge > 0 ? edge : null,
    folder: outputFolder.value.trim() || null,
  };
});

watch(currentOutput, (out) => {
  moduleOutput.value = out;
}, { deep: true });

// Filtered look options
const FILM_GROUP_DEFS: Array<{ key: FilmGroup; label: string }> = [
  { key: 'colour_negative', label: 'Colour negative' },
  { key: 'slide', label: 'Slide' },
  { key: 'motion_picture', label: 'Motion picture' },
  { key: 'black_and_white', label: 'Black and white' },
];
const filmLookGroups = computed(() =>
  FILM_GROUP_DEFS.map((def) => ({
    key: def.key,
    label: def.label,
    looks: filmLooks.value
      .filter((l) => l.group === def.key)
      .slice()
      .sort((a, b) => a.maker.localeCompare(b.maker) || a.name.localeCompare(b.name)),
  })).filter((g) => g.looks.length > 0),
);
const fujifilmLooks = computed(() => builtinLooks.value.filter((l) => l.maker.toLowerCase() === 'fujifilm'));
const ricohLooks = computed(() => builtinLooks.value.filter((l) => l.maker.toLowerCase() === 'ricoh'));

// Output destination
const outputDestination = computed(() => {
  const chosen = outputFolder.value.trim();
  if (chosen) return chosen;
  if (!folder.value.trim()) return '';
  return `${folder.value.replace(/\/+$/, '')}/Developed`;
});

// Active look for selection
const selectedLook = computed(() => {
  if (selection.value.length === 0) return '';
  const first = moduleAssignments.value[selection.value[0]]?.look ?? null;
  const allSame = selection.value.every(
    (name) => (moduleAssignments.value[name]?.look ?? null) === first,
  );
  if (!allSame) return '__mixed__';
  return first ?? '';
});

// Active grain for selection (DV-4)
const allSelectedHaveFilmLook = computed(() => {
  if (selection.value.length === 0) return false;
  return selection.value.every((name) => {
    const look = moduleAssignments.value[name]?.look;
    return !!look && look.startsWith('film:');
  });
});

const selectedGrain = computed<Grain | '__mixed__'>(() => {
  if (selection.value.length === 0) return 'fine';
  const first = moduleAssignments.value[selection.value[0]]?.grain ?? 'fine';
  const allSame = selection.value.every(
    (name) => (moduleAssignments.value[name]?.grain ?? 'fine') === first,
  );
  if (!allSame) return '__mixed__';
  return first;
});

// Active 85B daylight filter for tungsten film stocks (QL-1c)
const allSelectedHaveTungstenFilmLook = computed(() => {
  if (selection.value.length === 0) return false;
  return selection.value.every((name) => {
    const look = moduleAssignments.value[name]?.look;
    if (!look || !look.startsWith('film:')) return false;
    return !!filmLooks.value.find((f) => f.id === look)?.tungsten;
  });
});

const daylightFilterOf = (name: string) => moduleAssignments.value[name]?.daylight_filter ?? false;
const selectedDaylightFilter = computed<boolean | 'mixed'>(() => {
  if (selection.value.length === 0) return false;
  const first = daylightFilterOf(selection.value[0]);
  return selection.value.every((name) => daylightFilterOf(name) === first) ? first : 'mixed';
});

// DV-6: the film stock of the photograph on screen, which "Save as LUT" saves.
const lutStock = computed<string | null>(() => {
  if (!lastClicked.value) return null;
  const look = moduleAssignments.value[lastClicked.value]?.look;
  return look && look.startsWith('film:') ? look.slice('film:'.length) : null;
});
const lutNeutral = ref(false);
const isSavingLut = ref(false);
const lutPath = ref<string | null>(null);
const lutError = ref<string | null>(null);

// A tungsten stock starts with "Neutral grey (daylight)" ticked: as film it is blue in daylight.
watch(
  [lutStock, filmLooks],
  ([stock]) => {
    lutNeutral.value = !!filmLooks.value.find((f) => f.id === `film:${stock}`)?.tungsten;
    lutPath.value = null;
    lutError.value = null;
  },
  { immediate: true },
);

/** Saving a LUT writes one file and has nothing to do with the dry run, so it locks nothing. */
async function saveLut() {
  const stock = lutStock.value;
  if (!stock || isSavingLut.value) return;
  isSavingLut.value = true;
  lutPath.value = null;
  lutError.value = null;
  try {
    lutPath.value = await desktop.saveFilmLut(
      folder.value.trim(),
      stock,
      lutNeutral.value ? 'neutralgrey' : 'asfilm',
    );
  } catch (err: unknown) {
    lutError.value = err instanceof Error ? err.message : String(err);
  } finally {
    isSavingLut.value = false;
  }
}

const shownPhotoHasFilmLook = computed(() => {
  if (!lastClicked.value) return false;
  const assignment = moduleAssignments.value[lastClicked.value];
  return !!assignment?.look && assignment.look.startsWith('film:');
});

// Active exposure for selection
const selectedExposure = computed(() => {
  if (selection.value.length === 0) return 0.0;
  const first = moduleAssignments.value[selection.value[0]]?.exposure_ev ?? 0.0;
  const allSame = selection.value.every(
    (name) => (moduleAssignments.value[name]?.exposure_ev ?? 0.0) === first,
  );
  if (!allSame) return 0.0;
  return first;
});

// Active noise reduction for selection (DV-5)
// DV-9: lens correction, on unless a photograph's assignment turned it off.
const lensOf = (name: string) => moduleAssignments.value[name]?.lens_correction ?? true;
const selectedLens = computed<boolean | 'mixed'>(() => {
  if (selection.value.length === 0) return true;
  const first = lensOf(selection.value[0]);
  return selection.value.every((name) => lensOf(name) === first) ? first : 'mixed';
});

// DV-10 / AR-2: capture sharpening (50 on Rollchrome, Apple's default on Apple neutral).
const SHARPEN_DEFAULT = 50;
const appleDefaultsByPhoto = ref<Record<string, NeutralDefaults | null>>({});

const isAppleNeutralSelected = computed(() => {
  if (selection.value.length === 0) return false;
  return selection.value.every((name) => {
    const look = moduleAssignments.value[name]?.look ?? null;
    return look === null || look === NEUTRAL_LOOK;
  });
});

const activePhotoDefaults = computed<NeutralDefaults | null>(() => {
  const target = lastClicked.value ?? selection.value[0];
  if (!target) return null;
  return appleDefaultsByPhoto.value[target] ?? null;
});

const activeAppleDefaults = computed<NeutralDefaults | null>(() => {
  if (!isAppleNeutralSelected.value) return null;
  const d = activePhotoDefaults.value;
  if (!d || (d.noise_reduction == null && d.sharpness == null)) return null;
  return d;
});

watch(
  [folder, selection, lastClicked],
  async ([currentFolder, sel, last]) => {
    const trimmed = currentFolder.trim();
    const target = last ?? sel[0];
    if (!trimmed || !target) return;
    if (Object.prototype.hasOwnProperty.call(appleDefaultsByPhoto.value, target)) return;
    try {
      const defaults = await desktop.developNeutralDefaults(trimmed, target);
      if (folder.value.trim() === trimmed) {
        appleDefaultsByPhoto.value = { ...appleDefaultsByPhoto.value, [target]: defaults };
      }
    } catch {
      // Leave null; slider falls back to Rollchrome's default display.
    }
  },
  { immediate: true },
);

// QL-2: Live corrections (Light group): Temperature, Tint, Contrast, Highlights, Shadows.
const activeAsShotTemperature = computed(() => {
  const d = activePhotoDefaults.value;
  const raw = isAppleNeutralSelected.value
    ? (d?.apple_temperature ?? d?.temperature)
    : d?.temperature;
  return raw != null && Number.isFinite(raw) ? Math.round(raw) : 5500;
});

function lightFieldSame<K extends 'tint' | 'contrast' | 'highlights' | 'shadows'>(key: K): boolean {
  if (selection.value.length <= 1) return true;
  const first = moduleAssignments.value[selection.value[0]]?.[key] ?? 0;
  return selection.value.every((name) => (moduleAssignments.value[name]?.[key] ?? 0) === first);
}

function lightFieldValue<K extends 'tint' | 'contrast' | 'highlights' | 'shadows'>(key: K): number {
  if (selection.value.length === 0) return 0;
  if (!lightFieldSame(key)) return 0;
  return moduleAssignments.value[selection.value[0]]?.[key] ?? 0;
}

const isTemperatureMixed = computed(() => {
  if (selection.value.length <= 1) return false;
  const first = moduleAssignments.value[selection.value[0]]?.temperature ?? null;
  return !selection.value.every((name) => (moduleAssignments.value[name]?.temperature ?? null) === first);
});

const selectedTemperature = computed(() => {
  if (selection.value.length === 0 || isTemperatureMixed.value) return activeAsShotTemperature.value;
  const assigned = moduleAssignments.value[selection.value[0]]?.temperature ?? null;
  return assigned ?? activeAsShotTemperature.value;
});

const isTintMixed = computed(() => !lightFieldSame('tint'));
const selectedTint = computed(() => lightFieldValue('tint'));
const isContrastMixed = computed(() => !lightFieldSame('contrast'));
const selectedContrast = computed(() => lightFieldValue('contrast'));
const isHighlightsMixed = computed(() => !lightFieldSame('highlights'));
const selectedHighlights = computed(() => {
  const raw = lightFieldValue('highlights');
  return isAppleNeutralSelected.value ? Math.min(0, raw) : raw;
});
const isShadowsMixed = computed(() => !lightFieldSame('shadows'));
const selectedShadows = computed(() => lightFieldValue('shadows'));

function updateTemperature(value: number, draft: boolean) {
  const nextTemp = value === activeAsShotTemperature.value ? null : value;
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = { ...existing, temperature: nextTemp };
  }
  moduleAssignments.value = updated;
  triggerPreview(draft);
}

function onTemperatureInput(value: number) {
  updateTemperature(value, true);
}

function onTemperatureChange(value: number) {
  updateTemperature(value, false);
}

function onLightInput(key: 'tint' | 'contrast' | 'highlights' | 'shadows', value: number) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = { ...existing, [key]: value };
  }
  moduleAssignments.value = updated;
  triggerPreview(true);
}

function onLightChange(key: 'tint' | 'contrast' | 'highlights' | 'shadows', value: number) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = { ...existing, [key]: value };
  }
  moduleAssignments.value = updated;
  triggerPreview(false);
}

const selectedSharpening = computed(() => {
  if (selection.value.length === 0) return SHARPEN_DEFAULT;
  if (isAppleNeutralSelected.value) {
    const fallback = activeAppleDefaults.value?.sharpness ?? SHARPEN_DEFAULT;
    const first = moduleAssignments.value[selection.value[0]]?.apple_sharpness ?? null;
    const allSame = selection.value.every(
      (name) => (moduleAssignments.value[name]?.apple_sharpness ?? null) === first,
    );
    if (!allSame) return fallback;
    return first ?? fallback;
  }
  return moduleAssignments.value[selection.value[0]]?.capture_sharpening ?? SHARPEN_DEFAULT;
});

function onSharpenInput(value: number) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = isAppleNeutralSelected.value
      ? { ...existing, apple_sharpness: value }
      : { ...existing, capture_sharpening: value };
  }
  moduleAssignments.value = updated;
  if (isAppleNeutralSelected.value) {
    triggerPreview(true);
  }
}

function onSharpenChange(value: number) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = isAppleNeutralSelected.value
      ? { ...existing, apple_sharpness: value }
      : { ...existing, capture_sharpening: value };
  }
  moduleAssignments.value = updated;
  if (isAppleNeutralSelected.value) {
    triggerPreview(false);
  }
}

function onLensChange(lens_correction: boolean) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = { ...existing, lens_correction };
  }
  moduleAssignments.value = updated;
  triggerPreview();
}

const selectedNoiseReduction = computed(() => {
  if (selection.value.length === 0) return 25;
  if (isAppleNeutralSelected.value) {
    const fallback = activeAppleDefaults.value?.noise_reduction ?? 25;
    const first = moduleAssignments.value[selection.value[0]]?.apple_noise_reduction ?? null;
    const allSame = selection.value.every(
      (name) => (moduleAssignments.value[name]?.apple_noise_reduction ?? null) === first,
    );
    if (!allSame) return fallback;
    return first ?? fallback;
  }
  const first = moduleAssignments.value[selection.value[0]]?.noise_reduction ?? 25;
  const allSame = selection.value.every(
    (name) => (moduleAssignments.value[name]?.noise_reduction ?? 25) === first,
  );
  if (!allSame) return 25;
  return first;
});

// QL-3b: Film card and Light-tab section changed indicators
interface FilmCardInfo {
  mixed: boolean;
  name: string;
  meta: string | null;
  tungstenLine: string | null;
  printLine: string | null;
  creditLine: string | null;
}

const filmCardInfo = computed<FilmCardInfo>(() => {
  if (selectedLook.value === '__mixed__') {
    return { mixed: true, name: 'Mixed looks', meta: null, tungstenLine: null, printLine: null, creditLine: null };
  }
  const target = lastClicked.value ?? selection.value[0] ?? null;
  const assignment = target ? moduleAssignments.value[target] : undefined;
  const lookId = assignment?.look ?? null;
  if (!lookId || lookId === NEUTRAL_LOOK) {
    return { mixed: false, name: 'Neutral (Apple)', meta: 'Apple', tungstenLine: null, printLine: null, creditLine: null };
  }
  if (lookId === NEUTRAL_ROLLCHROME_LOOK) {
    return { mixed: false, name: 'Neutral (Rollchrome)', meta: 'Rollchrome', tungstenLine: null, printLine: null, creditLine: null };
  }
  if (lookId === SKIP_LOOK) {
    return { mixed: false, name: 'Skip', meta: null, tungstenLine: null, printLine: null, creditLine: null };
  }
  const film = filmLooks.value.find((f) => f.id === lookId);
  if (film) {
    const groupLabel = FILM_GROUP_DEFS.find((g) => g.key === film.group)?.label ?? null;
    const isoLabel = film.iso != null ? `ISO ${film.iso}` : null;
    const meta = [film.maker, isoLabel, groupLabel].filter(Boolean).join(' · ') || null;
    const tungstenLine = film.tungsten
      ? assignment?.daylight_filter
        ? 'Tungsten · 85B filter on'
        : 'Tungsten · blue in daylight'
      : null;
    const printLine = film.print_name ? `Printed on ${film.print_name}` : null;
    const creditLine =
      film.engine === 'qlick_lab'
        ? 'Film simulation: Qlick Lab (GPL-3.0-only), from spektrafilm · film data CC BY-SA 4.0.'
        : 'Film simulation: spektrafilm (GPL-3.0) · film data CC BY-SA 4.0.';
    return { mixed: false, name: film.name, meta, tungstenLine, printLine, creditLine };
  }
  const builtin = builtinLooks.value.find((b) => b.id === lookId);
  if (builtin) {
    return { mixed: false, name: builtin.name, meta: builtin.maker || null, tungstenLine: null, printLine: null, creditLine: null };
  }
  const lut = lutLibrary.value.luts.find((l) => l.name === lookId);
  if (lut) {
    return { mixed: false, name: lut.name, meta: 'My LUTs', tungstenLine: null, printLine: null, creditLine: null };
  }
  return { mixed: false, name: lookDisplayName(lookId), meta: null, tungstenLine: null, printLine: null, creditLine: null };
});

const noiseDefault = computed(() =>
  isAppleNeutralSelected.value ? (activeAppleDefaults.value?.noise_reduction ?? 25) : 25,
);
const sharpenDefault = computed(() =>
  isAppleNeutralSelected.value ? (activeAppleDefaults.value?.sharpness ?? SHARPEN_DEFAULT) : SHARPEN_DEFAULT,
);

const isExposureMixed = computed(() => {
  if (selection.value.length <= 1) return false;
  const first = moduleAssignments.value[selection.value[0]]?.exposure_ev ?? 0.0;
  return !selection.value.every((name) => (moduleAssignments.value[name]?.exposure_ev ?? 0.0) === first);
});

const isNoiseMixed = computed(() => {
  if (selection.value.length <= 1) return false;
  if (isAppleNeutralSelected.value) {
    const first = moduleAssignments.value[selection.value[0]]?.apple_noise_reduction ?? null;
    return !selection.value.every((name) => (moduleAssignments.value[name]?.apple_noise_reduction ?? null) === first);
  }
  const first = moduleAssignments.value[selection.value[0]]?.noise_reduction ?? 25;
  return !selection.value.every((name) => (moduleAssignments.value[name]?.noise_reduction ?? 25) === first);
});

const isSharpenMixed = computed(() => {
  if (selection.value.length <= 1) return false;
  if (isAppleNeutralSelected.value) {
    const first = moduleAssignments.value[selection.value[0]]?.apple_sharpness ?? null;
    return !selection.value.every((name) => (moduleAssignments.value[name]?.apple_sharpness ?? null) === first);
  }
  const first = moduleAssignments.value[selection.value[0]]?.capture_sharpening ?? SHARPEN_DEFAULT;
  return !selection.value.every((name) => (moduleAssignments.value[name]?.capture_sharpening ?? SHARPEN_DEFAULT) === first);
});

const isExposureChanged = computed(() => {
  if (selection.value.length === 0) return false;
  return isExposureMixed.value || selectedExposure.value !== 0;
});

const isWhiteBalanceChanged = computed(() => {
  if (selection.value.length === 0) return false;
  return (
    isTemperatureMixed.value ||
    selectedTemperature.value !== activeAsShotTemperature.value ||
    isTintMixed.value ||
    selectedTint.value !== 0
  );
});

const isToneChanged = computed(() => {
  if (selection.value.length === 0) return false;
  return (
    isContrastMixed.value ||
    selectedContrast.value !== 0 ||
    isHighlightsMixed.value ||
    selectedHighlights.value !== 0 ||
    isShadowsMixed.value ||
    selectedShadows.value !== 0
  );
});

const isDetailChanged = computed(() => {
  if (selection.value.length === 0) return false;
  return (
    isNoiseMixed.value ||
    selectedNoiseReduction.value !== noiseDefault.value ||
    isSharpenMixed.value ||
    selectedSharpening.value !== sharpenDefault.value ||
    selectedLens.value !== true
  );
});

// ---------------------------------------------------------------------------
// Actions: folder scan & sequential thumbnail loading
// ---------------------------------------------------------------------------

// Helper: look display name on thumbnails (RP-1 review item 6)
function lookDisplayName(lookId: string | null | undefined): string {
  if (!lookId || lookId === NEUTRAL_LOOK) return 'Neutral (Apple)';
  if (lookId === NEUTRAL_ROLLCHROME_LOOK) return 'Neutral (Rollchrome)';
  if (lookId === SKIP_LOOK) return 'Skip';
  const builtin = builtinLooks.value.find((b) => b.id === lookId);
  if (builtin) return builtin.name;
  const film = filmLooks.value.find((f) => f.id === lookId);
  if (film) return film.name;
  const lut = lutLibrary.value.luts.find((l) => l.name === lookId);
  if (lut) return lut.name;
  if (lookId.startsWith('film:')) {
    return lookId.slice('film:'.length);
  }
  if (lookId.startsWith('builtin:')) {
    return lookId.slice('builtin:'.length);
  }
  return lookId;
}

// ---------------------------------------------------------------------------
// Actions: folder scan & sequential thumbnail loading
// ---------------------------------------------------------------------------

async function loadFolder() {
  const currentPath = folder.value.trim();
  if (!currentPath) {
    photos.value = [];
    folderError.value = null;
    isChangingFolder.value = false;
    return;
  }

  isFolderLoading.value = true;
  folderError.value = null;
  for (const u of Object.values(thumbnailUrls.value)) {
    URL.revokeObjectURL(u);
  }
  thumbnailUrls.value = {};
  thumbnailErrors.value = {};
  const currentToken = ++thumbnailToken;

  try {
    const names = await desktop.listDevelopFolder(currentPath);
    if (currentToken !== thumbnailToken) return;

    photos.value = names;
    if (names.length > 0) {
      isChangingFolder.value = false;
    }

    // Initialize assignments for new photos
    const assignments = { ...moduleAssignments.value };
    for (const name of names) {
      if (!assignments[name]) {
        assignments[name] = { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
      }
    }
    moduleAssignments.value = assignments;

    // Keep selection valid
    const validSelection = selection.value.filter((s) => names.includes(s));
    if (validSelection.length === 0 && names.length > 0) {
      selection.value = [names[0]];
      lastClicked.value = names[0];
    } else {
      selection.value = validSelection;
      if (!lastClicked.value || !names.includes(lastClicked.value)) {
        lastClicked.value = validSelection[0] ?? names[0] ?? null;
      }
    }

    // Trigger preview for active photo
    triggerPreview();

    // Load thumbnails sequentially (one at a time, zero overlap)
    for (const name of names) {
      if (currentToken !== thumbnailToken) break;
      try {
        const bytes = await desktop.developThumbnail(currentPath, name);
        if (currentToken !== thumbnailToken) break;
        const blob = new Blob([bytes], { type: 'image/jpeg' });
        thumbnailUrls.value[name] = URL.createObjectURL(blob);
      } catch (err: unknown) {
        if (currentToken !== thumbnailToken) break;
        thumbnailErrors.value[name] = err instanceof Error ? err.message : String(err);
      }
    }
  } catch (err: unknown) {
    if (currentToken !== thumbnailToken) return;
    photos.value = [];
    isChangingFolder.value = false;
    folderError.value = err instanceof Error ? err.message : String(err);
  } finally {
    if (currentToken === thumbnailToken) {
      isFolderLoading.value = false;
    }
  }
}

// ---------------------------------------------------------------------------
// Actions: Selection
// ---------------------------------------------------------------------------


const filmstripItems = computed<FilmstripItem[]>(() => {
  return photos.value.map((name) => ({
    name,
    caption: lookDisplayName(moduleAssignments.value[name]?.look),
  }));
});

function handleSelect(name: string, modifiers: { meta: boolean; shift: boolean }) {
  if (modifiers.meta) {
    const next = new Set(selection.value);
    if (next.has(name)) {
      next.delete(name);
    } else {
      next.add(name);
    }
    selection.value = Array.from(next);
  } else if (modifiers.shift && lastClicked.value && photos.value.includes(lastClicked.value)) {
    const idx1 = photos.value.indexOf(lastClicked.value);
    const idx2 = photos.value.indexOf(name);
    const [start, end] = idx1 < idx2 ? [idx1, idx2] : [idx2, idx1];
    const range = photos.value.slice(start, end + 1);
    const next = new Set(selection.value);
    for (const item of range) next.add(item);
    selection.value = Array.from(next);
  } else {
    selection.value = [name];
  }
  lastClicked.value = name;
  triggerPreview();
}

function handleActivate(name: string) {
  selection.value = [name];
  lastClicked.value = name;
  triggerPreview();
}



function selectAll() {
  selection.value = [...photos.value];
  if (photos.value.length > 0 && !lastClicked.value) {
    lastClicked.value = photos.value[0];
    triggerPreview();
  }
}

// ---------------------------------------------------------------------------
// Actions: Look & Exposure assignment
// ---------------------------------------------------------------------------

function onLookChange(event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  if (value === '__mixed__') return;
  const look = value === '' || value === 'none' ? null : value;

  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = {
      ...existing,
      look,
      grain: existing.grain ?? 'fine',
      noise_reduction: existing.noise_reduction ?? 25,
    };
  }
  moduleAssignments.value = updated;
  triggerPreview();
}

function onGrainChange(event: Event) {
  const value = (event.target as HTMLSelectElement).value;
  if (value === '__mixed__') return;
  const grain = value as Grain;
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = { ...existing, grain };
  }
  moduleAssignments.value = updated;
  triggerPreview(false);
}

function onDaylightFilterChange(daylight_filter: boolean) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = { ...existing, daylight_filter };
  }
  moduleAssignments.value = updated;
  triggerPreview(false);
}

function onExposureInput(exposure_ev: number) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = { ...existing, exposure_ev };
  }
  moduleAssignments.value = updated;
  triggerPreview(true);
}

function onExposureChange(exposure_ev: number) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = { ...existing, exposure_ev };
  }
  moduleAssignments.value = updated;
  triggerPreview(false);
}

function onNoiseInput(value: number) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = isAppleNeutralSelected.value
      ? { ...existing, apple_noise_reduction: value }
      : { ...existing, noise_reduction: value };
  }
  moduleAssignments.value = updated;
  triggerPreview(true);
}

function onNoiseChange(value: number) {
  const updated = { ...moduleAssignments.value };
  for (const name of selection.value) {
    const existing = updated[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    updated[name] = isAppleNeutralSelected.value
      ? { ...existing, apple_noise_reduction: value }
      : { ...existing, noise_reduction: value };
  }
  moduleAssignments.value = updated;
  triggerPreview(false);
}

// ---------------------------------------------------------------------------
// Actions: Serialized at-most-one-in-flight preview rendering (RP-1 review item 1)
// ---------------------------------------------------------------------------

async function triggerPreview(draft = false) {
  const targetPhoto = lastClicked.value;
  const currentPath = folder.value.trim();
  if (!targetPhoto || !currentPath || !photos.value.includes(targetPhoto)) {
    if (previewUrl.value) {
      URL.revokeObjectURL(previewUrl.value);
      previewUrl.value = null;
    }
    previewError.value = null;
    pendingPreviewState = null;
    return;
  }

  const assignment = moduleAssignments.value[targetPhoto] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
  const isApple = assignment.look === null || assignment.look === NEUTRAL_LOOK;
  const highlights = isApple ? Math.min(0, assignment.highlights ?? 0) : (assignment.highlights ?? 0);
  const wanted: WantedPreviewState = {
    folder: currentPath,
    name: targetPhoto,
    look: assignment.look === SKIP_LOOK ? null : (assignment.look ?? NEUTRAL_LOOK),
    exposure_ev: assignment.exposure_ev,
    draft,
    grain: assignment.grain ?? 'fine',
    noise_reduction: assignment.noise_reduction ?? 25,
    lens_correction: assignment.lens_correction ?? true,
    apple_noise_reduction: assignment.apple_noise_reduction ?? null,
    apple_sharpness: assignment.apple_sharpness ?? null,
    temperature: assignment.temperature ?? null,
    tint: assignment.tint ?? 0,
    contrast: assignment.contrast ?? 0,
    highlights,
    shadows: assignment.shadows ?? 0,
    daylight_filter: assignment.daylight_filter ?? false,
  };

  if (previewInFlight) {
    pendingPreviewState = wanted;
    return;
  }

  await executePreview(wanted);
}

async function executePreview(wanted: WantedPreviewState) {
  previewInFlight = true;
  pendingPreviewState = null;
  const seq = ++previewSeq;
  isPreviewLoading.value = true;
  previewError.value = null;

  try {
    const frame = await desktop.previewDevelop(
      wanted.folder,
      wanted.name,
      wanted.look,
      wanted.exposure_ev,
      wanted.draft,
      wanted.grain,
      wanted.noise_reduction,
      wanted.lens_correction,
      wanted.apple_noise_reduction,
      wanted.apple_sharpness,
      wanted.temperature,
      wanted.tint,
      wanted.contrast,
      wanted.highlights,
      wanted.shadows,
      wanted.daylight_filter,
    );
    if (seq === previewSeq) {
      if (previewUrl.value) {
        URL.revokeObjectURL(previewUrl.value);
      }
      const blob = new Blob([frame.image], { type: 'image/jpeg' });
      previewUrl.value = URL.createObjectURL(blob);
      previewHistogram.value = frame.histogram;
    }
  } catch (err: unknown) {
    if (seq === previewSeq) {
      previewError.value = err instanceof Error ? err.message : String(err);
    }
  } finally {
    previewInFlight = false;
    if (pendingPreviewState !== null) {
      const next = pendingPreviewState;
      pendingPreviewState = null;
      executePreview(next);
    } else if (seq === previewSeq) {
      isPreviewLoading.value = false;
    }
  }
}

// ---------------------------------------------------------------------------
// Actions: Dry run & Lock discipline (RP-1 review item 5)
// ---------------------------------------------------------------------------

function makeItems(): DevelopItem[] {
  const targetPhotos =
    scope.value === 'selected'
      ? photos.value.filter((name) => selection.value.includes(name))
      : photos.value;

  return targetPhotos.map((name) => {
    const a = moduleAssignments.value[name] ?? { look: null, exposure_ev: 0.0, grain: 'fine', noise_reduction: 25 };
    const isApple = a.look === null || a.look === NEUTRAL_LOOK;
    return {
      name,
      // An unassigned photograph is "Neutral (Apple)": developed with Apple's RAW engine. Only "Skip" leaves it out.
      look: a.look === SKIP_LOOK ? null : (a.look ?? NEUTRAL_LOOK),
      exposure_ev: a.exposure_ev,
      grain: a.grain ?? 'fine',
      noise_reduction: a.noise_reduction ?? 25,
      lens_correction: a.lens_correction ?? true,
      capture_sharpening: a.capture_sharpening ?? SHARPEN_DEFAULT,
      apple_noise_reduction: a.apple_noise_reduction ?? null,
      apple_sharpness: a.apple_sharpness ?? null,
      temperature: a.temperature ?? null,
      tint: a.tint ?? 0,
      contrast: a.contrast ?? 0,
      highlights: isApple ? Math.min(0, a.highlights ?? 0) : (a.highlights ?? 0),
      shadows: a.shadows ?? 0,
      daylight_filter: a.daylight_filter ?? false,
    };
  });
}

const currentItemsJson = computed(() =>
  JSON.stringify({
    scope: scope.value,
    items: makeItems(),
  })
);
// The output settings are part of what a dry run reviewed, so changing them locks Run too.
const currentFormatJson = computed(() =>
  JSON.stringify({ format: currentFormat.value, output: currentOutput.value }),
);

const settingsChanged = computed(() => {
  if (!reviewed.value) return false;
  return (
    reviewed.value.folder !== folder.value.trim() ||
    reviewed.value.itemsJson !== currentItemsJson.value ||
    reviewed.value.formatJson !== currentFormatJson.value
  );
});

const canPlan = computed(() => {
  if (isPlanning.value || isDeveloping.value) return false;
  if (!folder.value.trim() || photos.value.length === 0) return false;
  if (scope.value === 'selected' && selection.value.length === 0) return false;
  return true;
});

const canRun = computed(() => {
  return (
    reviewed.value !== null &&
    !settingsChanged.value &&
    !isPlanning.value &&
    !isDeveloping.value &&
    (reviewedPlan.value?.actions.length ?? 0) > 0
  );
});

const lockReasons = computed(() => {
  if (isDeveloping.value) {
    return ['Development is in progress.'];
  }
  const reasons: string[] = [];
  if (isPlanning.value) {
    reasons.push('Work is in progress.');
  }
  if (!folder.value.trim()) {
    reasons.push('Choose a folder of RAW files.');
  } else if (photos.value.length === 0) {
    reasons.push('The selected folder contains no RAW files.');
  } else if (scope.value === 'selected' && selection.value.length === 0) {
    reasons.push('Select at least one photograph to develop.');
  }
  if (settingsChanged.value) {
    reasons.push(
      'Settings have changed since the dry run — run it again so the review matches what will be developed.',
    );
  } else if (!reviewed.value) {
    reasons.push(
      'Run is unavailable until a dry run of these settings has been reviewed.',
    );
  }
  return reasons;
});

async function runDryRun() {
  if (!canPlan.value) return;
  isPlanning.value = true;
  planError.value = null;

  try {
    const items = makeItems();
    const plan = await desktop.planDevelop(
      folder.value.trim(),
      items,
      currentFormat.value,
      currentOutput.value,
    );
    reviewedPlan.value = plan;
    reviewed.value = {
      folder: folder.value.trim(),
      itemsJson: currentItemsJson.value,
      formatJson: currentFormatJson.value,
    };
    if (strip) strip.detailsOpen = true;
  } catch (err: unknown) {
    reviewedPlan.value = null;
    reviewed.value = null;
    planError.value = err instanceof Error ? err.message : String(err);
  } finally {
    isPlanning.value = false;
  }
}

async function runDevelop() {
  if (!canRun.value) return;
  isDeveloping.value = true;
  jobId.value = null;
  planError.value = null;

  try {
    const items = makeItems();
    const id = await desktop.applyDevelop(
      folder.value.trim(),
      items,
      currentFormat.value,
      currentOutput.value,
    );
    jobId.value = id;
    if (strip) strip.detailsOpen = true;
  } catch (err: unknown) {
    isDeveloping.value = false;
    planError.value = err instanceof Error ? err.message : String(err);
  }
}

async function handleCancelJob() {
  if (!jobId.value) return;
  try {
    await desktop.cancelJob(jobId.value);
  } catch (err: unknown) {
    planError.value = `Failed to cancel job: ${err instanceof Error ? err.message : String(err)}`;
  }
}

function handleJobDone() {
  isDeveloping.value = false;
}

// ---------------------------------------------------------------------------
// Lifecycle & initialization (RP-1 review items 3, 4)
// ---------------------------------------------------------------------------

onBeforeUnmount(() => {
  isMounted.value = false;
  stageObserver?.disconnect();
  stageObserver = null;
  insetObserver?.disconnect();
  insetObserver = null;
  if (strip) strip.detailsInsetRight = 0;
  window.removeEventListener('resize', onWindowResize);
  window.removeEventListener('keydown', onWindowKeyDown);
  window.removeEventListener('pointermove', onWindowPointerMove);
  window.removeEventListener('pointerup', onWindowPointerUp);
  isEnlarged.value = false;
  thumbnailToken++;
  for (const u of Object.values(thumbnailUrls.value)) {
    URL.revokeObjectURL(u);
  }
  thumbnailUrls.value = {};
  if (previewUrl.value) {
    URL.revokeObjectURL(previewUrl.value);
    previewUrl.value = null;
  }
});

onMounted(async () => {
  isMounted.value = true;
  hasTopbarContext.value = Boolean(document.getElementById('topbar-context'));
  window.addEventListener('resize', onWindowResize);
  window.addEventListener('keydown', onWindowKeyDown);
  window.addEventListener('pointermove', onWindowPointerMove);
  window.addEventListener('pointerup', onWindowPointerUp);

  nextTick(() => {
    const clamped = clampSettingsWidth(settingsWidth.value);
    if (clamped !== settingsWidth.value) {
      settingsWidth.value = clamped;
      saveSettingsWidth(clamped);
    }
  });

  try {
    const [looks, films, luts] = await Promise.all([
      desktop.listBuiltinLooks(),
      desktop.listFilmLooks(),
      desktop.listLuts(),
    ]);
    builtinLooks.value = looks;
    filmLooks.value = films;
    lutLibrary.value = luts;
  } catch (err) {
    console.error('Failed to load looks:', err);
  }

  // Re-attach to existing job if running, or clear if finished
  if (jobId.value) {
    try {
      const currentJob = await desktop.job(jobId.value);
      if (
        currentJob.status === 'completed' ||
        currentJob.status === 'cancelled' ||
        currentJob.status === 'failed'
      ) {
        isDeveloping.value = false;
      }
    } catch {
      isDeveloping.value = false;
    }
  }

  if (folder.value) {
    loadFolder();
  }
});
</script>

<template>
  <div class="develop-page" :class="{ 'develop-page--compact': !showFolderRow && !hasFolderStatus }">

    <!-- Top bar (one row): RAW folder field, photograph count, Select all button -->
    <div v-if="showFolderRow || hasFolderStatus" class="develop-top">
      <header v-if="showFolderRow" ref="folderBarRef" class="top-bar">
        <div class="top-bar__folder" @keydown.escape="onFolderFieldEscape">
          <PathField
            v-model="folder"
            label="RAW folder"
            placeholder="/path/to/raw/photos"
            :roots="roots"
            :roots-error="rootsError"
            :list="listRoots"
            :disabled="isDeveloping || isPlanning"
            :overlay="true"
            data-testid="develop-folder-input"
          />
        </div>
        <div v-if="photos.length > 0 || (isFolderOpen && isChangingFolder)" class="top-bar__actions">
          <template v-if="photos.length > 0">
            <span class="mono photo-count">{{ photos.length }} photographs</span>
            <button
              type="button"
              class="secondary select-all-btn"
              data-testid="select-all-button"
              :disabled="isDeveloping"
              @click="selectAll"
            >
              Select all
            </button>
          </template>
          <button
            v-if="isFolderOpen && isChangingFolder"
            type="button"
            class="secondary folder-done-btn"
            data-testid="folder-done"
            @click="isChangingFolder = false"
          >
            Done
          </button>
        </div>
      </header>

      <div v-if="folderError" class="error-line" role="alert">
        {{ folderError }}
      </div>
      <div v-else-if="!isFolderLoading && folder.trim() && photos.length === 0" class="muted-note">
        No RAW files found in this folder.
      </div>
    </div>

    <Teleport v-if="isMounted && !showFolderRow" to="#topbar-context" :disabled="!hasTopbarContext">
      <div class="topbar-folder-chip" :class="{ 'topbar-folder-chip--inline': !hasTopbarContext }">
        <span class="mono topbar-folder-chip__name" :title="folder.trim()">{{ folderChipLabel }}</span>
        <span class="mono photo-count">{{ photos.length }} photographs</span>
        <button
          type="button"
          class="secondary select-all-btn"
          data-testid="select-all-button"
          :disabled="isDeveloping"
          @click="selectAll"
        >
          Select all
        </button>
        <button
          type="button"
          class="secondary folder-change-btn"
          data-testid="folder-change"
          :disabled="isDeveloping || isPlanning"
          @click="openChangeFolder"
        >
          Change…
        </button>
      </div>
    </Teleport>

    <!-- Main workspace: Preview + Divider + Controls & Filmstrip below preview -->
    <div
      v-if="photos.length > 0"
      ref="workspaceEl"
      class="workspace"
      :style="{ '--settings-width': `${settingsWidth}px` }"
    >
      <!-- Preview panel -->
      <section class="preview-panel">
        <div class="preview-box" data-testid="preview-container">
          <div class="preview-header">
            <span class="preview-title mono">
              {{ lastClicked ?? 'No photograph selected' }}
            </span>
            <div class="preview-header-actions">
              <span v-if="isPreviewLoading" class="preview-loading mono">
                Developing<span class="cursor">_</span>
              </span>
              <button
                v-if="previewUrl"
                type="button"
                class="secondary preview-enlarge-btn"
                data-testid="preview-enlarge"
                @click="isEnlarged = true"
              >
                Enlarge
              </button>
              <button
                type="button"
                class="secondary preview-histogram-btn"
                data-testid="histogram-toggle"
                :class="{ active: histogramVisible }"
                :aria-pressed="histogramVisible"
                title="Histogram (H)"
                @click="toggleHistogramVisible"
              >
                Histogram
              </button>
            </div>
          </div>

          <p
            v-if="shotCaption"
            class="shot-caption mono"
            data-testid="shot-caption"
            :title="shotCaption"
          >
            {{ shotCaption }}
          </p>

          <div ref="previewDisplayEl" class="preview-display">
            <Histogram
              v-show="histogramVisible && !isEnlarged"
              v-model:mode="histogramMode"
              class="preview-display__histogram"
              :histogram="previewHistogram"
              :overlay="true"
              @pointerdown.stop
              @wheel.stop
            />
            <div v-if="previewUrl" class="preview-frame" :style="previewFrameStyle">
              <img
                :src="previewUrl"
                :alt="lastClicked ?? 'Preview'"
                class="preview-img"
                data-testid="preview-image"
                @load="onPreviewImageLoad"
              />
              <span class="crop-mark crop-mark--tl" aria-hidden="true" />
              <span class="crop-mark crop-mark--tr" aria-hidden="true" />
              <span class="crop-mark crop-mark--bl" aria-hidden="true" />
              <span class="crop-mark crop-mark--br" aria-hidden="true" />
            </div>
            <div v-else-if="previewError" class="preview-error">
              {{ previewError }}
            </div>
            <div v-else class="preview-empty muted">
              Click a photograph to preview
            </div>
          </div>
        </div>
      </section>

      <!-- Divider -->
      <div
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize settings panel"
        tabindex="0"
        data-testid="develop-settings-divider"
        class="develop-settings-divider"
        :aria-valuenow="settingsWidth"
        :aria-valuemin="MIN_SETTINGS_WIDTH"
        :aria-valuemax="MAX_SETTINGS_WIDTH"
        @pointerdown="onDividerPointerDown"
        @pointermove="onDividerPointerMove"
        @pointerup="onDividerPointerUp"
        @pointercancel="onDividerPointerUp"
        @keydown="onDividerKeyDown"
      />

      <!-- Bottom filmstrip (under preview + divider) -->
      <div class="workspace-filmstrip">
        <Filmstrip
          :items="filmstripItems"
          :thumbnail-urls="thumbnailUrls"
          :thumbnail-errors="thumbnailErrors"
          :selection="selection"
          :active="lastClicked"
          @select="handleSelect"
          @activate="handleActivate"
          @select-all="selectAll"
        />
      </div>

      <!-- Right: Floating inspector in three tabs (QL-3b) -->
      <aside ref="controlsPanelRef" class="controls-panel panel--floating">
        <div class="inspector-tabs">
          <SegmentedControl
            v-model="inspectorTab"
            :options="INSPECTOR_TABS"
            label="Settings"
            role="tabs"
            size="sm"
            id-prefix="develop-tab"
          />
        </div>

        <!-- Look tab -->
        <div
          v-show="inspectorTab === 'look'"
          id="develop-tab-look-panel"
          role="tabpanel"
          aria-labelledby="develop-tab-look"
          class="inspector-panel"
        >
          <div class="section film-card" data-testid="film-card">
            <div class="film-card__name">{{ filmCardInfo.name }}</div>
            <template v-if="!filmCardInfo.mixed">
              <div v-if="filmCardInfo.meta" class="film-card__meta">{{ filmCardInfo.meta }}</div>
              <div v-if="filmCardInfo.printLine" class="film-card__print" data-testid="film-print">
                {{ filmCardInfo.printLine }}
              </div>
              <div v-if="filmCardInfo.tungstenLine" class="film-card__tungsten">
                {{ filmCardInfo.tungstenLine }}
              </div>
              <div v-if="shownPhotoHasFilmLook && filmCardInfo.creditLine" class="film-credit-line muted" data-testid="film-credit">
                {{ filmCardInfo.creditLine }}
              </div>
            </template>
          </div>

          <div class="section adjustments-box" :class="{ disabled: selection.length === 0 }">
            <div class="selection-summary mono">
              Selection: {{ selection.length }} of {{ photos.length }} selected
            </div>

            <!-- Film look picker -->
            <div class="control-row">
              <label class="control-label" for="develop-look-select">Film look</label>
              <select
                id="develop-look-select"
                class="look-select"
                data-testid="look-select"
                :disabled="selection.length === 0 || isDeveloping"
                :value="selectedLook"
                @change="onLookChange"
              >
                <option v-if="selectedLook === '__mixed__'" value="__mixed__" disabled>
                  (Multiple looks selected)
                </option>
                <optgroup label="Neutral">
                  <option value="">Neutral (Apple)</option>
                  <option :value="NEUTRAL_ROLLCHROME_LOOK" data-testid="look-neutral-rollchrome">
                    Neutral (Rollchrome)
                  </option>
                  <option value="skip" data-testid="look-skip">Skip (don't develop)</option>
                </optgroup>
                <optgroup
                  v-for="group in filmLookGroups"
                  :key="group.key"
                  :label="group.label"
                >
                  <option
                    v-for="look in group.looks"
                    :key="look.id"
                    :value="look.id"
                  >
                    {{ look.name }}
                  </option>
                </optgroup>
                <optgroup v-if="fujifilmLooks.length" label="Fujifilm">
                  <option
                    v-for="look in fujifilmLooks"
                    :key="look.id"
                    :value="look.id"
                  >
                    {{ look.name }}
                  </option>
                </optgroup>
                <optgroup v-if="ricohLooks.length" label="Ricoh">
                  <option
                    v-for="look in ricohLooks"
                    :key="look.id"
                    :value="look.id"
                  >
                    {{ look.name }}
                  </option>
                </optgroup>
                <optgroup v-if="lutLibrary.luts.length" label="My LUTs">
                  <option
                    v-for="lut in lutLibrary.luts"
                    :key="lut.name"
                    :value="lut.name"
                  >
                    {{ lut.name }}
                  </option>
                </optgroup>
              </select>
            </div>

            <!-- Grain setting for film looks (DV-4) -->
            <div v-if="allSelectedHaveFilmLook" class="control-row">
              <label class="control-label" for="develop-grain-select">Grain</label>
              <select
                id="develop-grain-select"
                class="look-select"
                data-testid="grain-select"
                :disabled="selection.length === 0 || isDeveloping"
                :value="selectedGrain"
                @change="onGrainChange"
              >
                <option v-if="selectedGrain === '__mixed__'" value="__mixed__" disabled>
                  (Multiple)
                </option>
                <option value="off">Off</option>
                <option value="fine">Fine</option>
                <option value="standard">35 mm</option>
              </select>
            </div>

            <!-- Wratten 85B daylight filter for tungsten film stocks (QL-1c) -->
            <div v-if="allSelectedHaveTungstenFilmLook" class="control-row">
              <label
                class="checkbox"
                title="Tungsten film is blue in daylight. An 85B on the lens balances it."
              >
                <input
                  type="checkbox"
                  data-testid="daylight-filter"
                  title="Tungsten film is blue in daylight. An 85B on the lens balances it."
                  :checked="selectedDaylightFilter === true"
                  :indeterminate="selectedDaylightFilter === 'mixed'"
                  :disabled="selection.length === 0 || isDeveloping"
                  @change="onDaylightFilterChange(($event.target as HTMLInputElement).checked)"
                />
                85B filter (daylight)
                <span v-if="selectedDaylightFilter === 'mixed'" class="muted mono" data-testid="daylight-filter-mixed">(mixed)</span>
              </label>
            </div>

            <!-- Save the film stock as a LUT for other editors (DV-6) -->
            <div v-if="lutStock" class="control-row lut-row">
              <label class="checkbox">
                <input
                  v-model="lutNeutral"
                  type="checkbox"
                  data-testid="lut-neutral"
                  :disabled="isSavingLut"
                />
                Neutral grey (daylight)
              </label>
              <button
                type="button"
                class="secondary"
                data-testid="save-lut"
                :disabled="isSavingLut || !folder.trim()"
                @click="saveLut"
              >
                {{ isSavingLut ? 'Saving LUT…' : 'Save as LUT' }}
              </button>
              <div v-if="lutPath" class="muted mono lut-path" data-testid="lut-path">
                Saved: {{ lutPath }}
              </div>
              <div v-if="lutError" class="error-line" role="alert">{{ lutError }}</div>
            </div>
          </div>
        </div>

        <!-- Light tab -->
        <div
          v-show="inspectorTab === 'light'"
          id="develop-tab-light-panel"
          role="tabpanel"
          aria-labelledby="develop-tab-light"
          class="inspector-panel"
        >
          <CollapsibleSection
            title="EXPOSURE"
            test-id="section-exposure"
            :show-reset="false"
            :changed="isExposureChanged"
            :disabled="selection.length === 0"
          >
            <AdjustmentSlider
              label="Exposure"
              :min="-4"
              :max="4"
              :step="0.1"
              unit=" EV"
              :default-value="0"
              :model-value="selectedExposure"
              :disabled="selection.length === 0 || isDeveloping"
              test-id="exposure-slider"
              @change="onExposureChange"
              @update:model-value="onExposureInput"
            />
          </CollapsibleSection>

          <CollapsibleSection
            title="WHITE BALANCE"
            test-id="section-white-balance"
            :show-reset="false"
            :changed="isWhiteBalanceChanged"
            :disabled="selection.length === 0"
          >
            <AdjustmentSlider
              label="Temperature"
              :min="2000"
              :max="12000"
              :step="50"
              unit=" K"
              :default-value="activeAsShotTemperature"
              :marker-value="activeAsShotTemperature"
              :model-value="selectedTemperature"
              :tag="isTemperatureMixed ? 'mixed' : undefined"
              :disabled="selection.length === 0 || isDeveloping"
              track="temperature"
              test-id="temperature-slider"
              @change="onTemperatureChange"
              @update:model-value="onTemperatureInput"
            />
            <AdjustmentSlider
              label="Tint"
              :min="-100"
              :max="100"
              :step="1"
              :default-value="0"
              :model-value="selectedTint"
              :tag="isTintMixed ? 'mixed' : undefined"
              :disabled="selection.length === 0 || isDeveloping"
              track="tint"
              test-id="tint-slider"
              @change="onLightChange('tint', $event)"
              @update:model-value="onLightInput('tint', $event)"
            />
          </CollapsibleSection>

          <CollapsibleSection
            title="TONE"
            test-id="section-tone"
            :show-reset="false"
            :changed="isToneChanged"
            :disabled="selection.length === 0"
          >
            <AdjustmentSlider
              label="Contrast"
              :min="-100"
              :max="100"
              :step="1"
              :default-value="0"
              :model-value="selectedContrast"
              :tag="isContrastMixed ? 'mixed' : undefined"
              :disabled="selection.length === 0 || isDeveloping"
              test-id="contrast-slider"
              @change="onLightChange('contrast', $event)"
              @update:model-value="onLightInput('contrast', $event)"
            />
            <AdjustmentSlider
              label="Highlights"
              :min="-100"
              :max="isAppleNeutralSelected ? 0 : 100"
              :step="1"
              :default-value="0"
              :model-value="selectedHighlights"
              :tag="isHighlightsMixed ? 'mixed' : undefined"
              :title="isAppleNeutralSelected ? 'Apple\'s engine can only recover highlights' : undefined"
              :disabled="selection.length === 0 || isDeveloping"
              test-id="highlights-slider"
              @change="onLightChange('highlights', $event)"
              @update:model-value="onLightInput('highlights', $event)"
            />
            <AdjustmentSlider
              label="Shadows"
              :min="-100"
              :max="100"
              :step="1"
              :default-value="0"
              :model-value="selectedShadows"
              :tag="isShadowsMixed ? 'mixed' : undefined"
              :disabled="selection.length === 0 || isDeveloping"
              test-id="shadows-slider"
              @change="onLightChange('shadows', $event)"
              @update:model-value="onLightInput('shadows', $event)"
            />
          </CollapsibleSection>

          <CollapsibleSection
            title="DETAIL"
            test-id="section-detail"
            :show-reset="false"
            :changed="isDetailChanged"
            :disabled="selection.length === 0"
          >
            <AdjustmentSlider
              label="Noise reduction"
              :min="0"
              :max="100"
              :step="5"
              :default-value="noiseDefault"
              :model-value="selectedNoiseReduction"
              :tag="isAppleNeutralSelected ? 'Apple' : undefined"
              :disabled="selection.length === 0 || isDeveloping"
              test-id="noise-slider"
              data-testid="noise-slider"
              @change="onNoiseChange"
              @update:model-value="onNoiseInput"
            />
            <AdjustmentSlider
              label="Capture sharpening"
              :min="0"
              :max="100"
              :step="5"
              :default-value="sharpenDefault"
              :model-value="selectedSharpening"
              :tag="isAppleNeutralSelected ? 'Apple' : undefined"
              :disabled="selection.length === 0 || isDeveloping"
              test-id="sharpen-slider"
              data-testid="sharpen-slider"
              @change="onSharpenChange"
              @update:model-value="onSharpenInput"
            />
            <div class="control-row">
              <label class="checkbox">
                <input
                  type="checkbox"
                  data-testid="lens-correction"
                  :checked="selectedLens === true"
                  :indeterminate="selectedLens === 'mixed'"
                  :disabled="selection.length === 0 || isDeveloping"
                  @change="onLensChange(($event.target as HTMLInputElement).checked)"
                />
                Lens correction
              </label>
            </div>
          </CollapsibleSection>
        </div>

        <!-- Output tab -->
        <div
          v-show="inspectorTab === 'output'"
          id="develop-tab-output-panel"
          role="tabpanel"
          aria-labelledby="develop-tab-output"
          class="inspector-panel"
        >
          <div class="section output-box">
            <span class="section__head">OUTPUT</span>
            <div class="format-toggle" role="radiogroup" aria-label="Output format">
              <label class="format-option">
                <input
                  v-model="outputType"
                  type="radio"
                  value="jpeg"
                  :disabled="isDeveloping"
                  data-testid="format-jpeg"
                />
                <span>JPEG (sRGB)</span>
              </label>
              <label class="format-option">
                <input
                  v-model="outputType"
                  type="radio"
                  value="tiff"
                  :disabled="isDeveloping"
                  data-testid="format-tiff"
                />
                <span>TIFF (16-bit ProPhoto RGB)</span>
              </label>
              <label class="format-option">
                <input
                  v-model="outputType"
                  type="radio"
                  value="both"
                  :disabled="isDeveloping"
                  data-testid="format-both"
                />
                <span>JPEG + TIFF</span>
              </label>
            </div>

            <div v-if="outputType !== 'tiff'" class="quality-row">
              <label for="develop-jpeg-quality" class="control-label">Quality</label>
              <input
                id="develop-jpeg-quality"
                v-model.number="jpegQuality"
                type="number"
                min="1"
                max="100"
                class="quality-input"
                data-testid="jpeg-quality-input"
                :disabled="isDeveloping"
              />
            </div>

            <div class="quality-row">
              <label for="develop-long-edge" class="control-label">Long edge, px</label>
              <input
                id="develop-long-edge"
                v-model="longEdge"
                type="number"
                min="1"
                step="1"
                placeholder="full"
                class="quality-input"
                data-testid="long-edge-input"
                :disabled="isDeveloping"
              />
            </div>

            <PathField
              v-model="outputFolder"
              label="Output folder"
              placeholder="Developed, beside the photographs"
              :roots="roots"
              :roots-error="rootsError"
              :list="listRoots"
              :disabled="isDeveloping || isPlanning"
              :overlay="true"
              data-testid="develop-output-folder"
            />

            <div class="destination-note muted mono" data-testid="destination-note">
              Destination: <code>{{ outputDestination }}</code>
            </div>
          </div>
        </div>

      <!-- Run and Dry-run action buttons -->
      <footer class="actions-box controls-footer">
        <div class="scope-toggle" role="radiogroup" aria-label="Develop scope">
          <label class="scope-option">
            <input
              v-model="scope"
              type="radio"
              value="all"
              :disabled="isDeveloping"
              data-testid="scope-all"
            />
            <span>All photographs ({{ photos.length }})</span>
          </label>
          <label class="scope-option">
            <input
              v-model="scope"
              type="radio"
              value="selected"
              :disabled="isDeveloping"
              data-testid="scope-selected"
            />
            <span>Selected only ({{ selection.length }})</span>
          </label>
        </div>

        <div class="action-buttons">
          <button
            type="button"
            class="secondary dry-run-btn"
            data-testid="dry-run-button"
            :disabled="!canPlan"
            @click="runDryRun"
          >
            <template v-if="isPlanning">
              Planning<span class="cursor">_</span>
            </template>
            <template v-else>
              Dry run
            </template>
          </button>

          <button
            type="button"
            class="primary run-btn"
            data-testid="run-button"
            :disabled="!canRun"
            @click="runDevelop"
          >
            <template v-if="isDeveloping && !jobId">
              Starting<span class="cursor">_</span>
            </template>
            <template v-else>
              Develop
            </template>
          </button>
        </div>

        <div
          v-if="lockReasons.length"
          class="gate-explanation"
          data-testid="gate-explanation"
          role="status"
        >
          <p v-for="reason in lockReasons" :key="reason">{{ reason }}</p>
        </div>
      </footer>
    </aside>
    </div>

    <!-- Enlarge overlay (DV-17) -->
    <div
      v-if="isEnlarged && previewUrl"
      class="preview-overlay"
      data-testid="preview-overlay"
    >
      <button
        type="button"
        class="secondary preview-overlay-close"
        data-testid="preview-overlay-close"
        @click="isEnlarged = false"
      >
        Close
      </button>
      <img
        :src="previewUrl"
        :alt="lastClicked ?? 'Preview'"
        class="preview-overlay-img"
        @click="isEnlarged = false"
      />
    </div>

    <Teleport defer to="#status-strip-line" :disabled="!strip">
      <span v-if="strip && (statusLineText || isJobRunning)" data-testid="status-line">
        <template v-if="isJobRunning">
          <JobProgress
            compact
            :job-id="jobId"
            :can-cancel="true"
            timing-item="photograph"
            @cancel="handleCancelJob"
            @done="handleJobDone"
          />
        </template>
        <template v-else>
          {{ statusLineText }}
        </template>
      </span>
    </Teleport>

    <Teleport defer to="#status-strip-details" :disabled="!strip">
      <!-- Review plan details -->
      <section v-if="reviewedPlan" class="review-section" data-testid="review-section">
        <header class="review-head">
          <h2>Review summary</h2>
          <span class="badge">{{ reviewedPlan.actions.length }} to develop</span>
        </header>

        <div class="rule-box">
          <p class="rule-line">
            Format:
            <strong>
              {{ reviewedPlan.format.kind === 'tiff' ? '16-bit TIFF (ProPhoto RGB)' : `JPEG quality ${reviewedPlan.format.quality}` }}
            </strong>
            into <code>{{ outputDestination }}</code>
          </p>
          <p class="rule-line muted">
            Existing files are never overwritten. Metadata and EXIF orientation are preserved on all outputs.
          </p>
        </div>

        <div v-if="reviewedPlan.skipped.length" class="skipped-section" data-testid="skipped-section">
          <h3>Skipped items ({{ reviewedPlan.skipped.length }})</h3>
          <ul class="skipped-list">
            <li
              v-for="skip in reviewedPlan.skipped"
              :key="skip.file"
              class="skipped-row mono"
              data-testid="skipped-item"
            >
              <span class="skipped-file">{{ skip.file }}</span>
              <span class="skipped-reason">— {{ skip.reason }}</span>
            </li>
          </ul>
        </div>
      </section>

      <!-- Errors and feedback -->
      <div v-if="planError" class="error-banner" role="alert">
        {{ planError }}
      </div>

      <!-- Active Job Progress with Cancel -->
      <section v-if="jobId" class="job-section" data-testid="job-section">
        <JobProgress
          :job-id="jobId"
          :can-cancel="true"
          timing-item="photograph"
          @cancel="handleCancelJob"
          @done="handleJobDone"
        />
      </section>
    </Teleport>
  </div>
</template>

<style scoped>
.develop-page {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  gap: var(--space-3);
  flex: 1 1 0;
  height: 100%;
  min-height: 0;
  width: 100%;
  box-sizing: border-box;
}

.develop-page--compact {
  grid-template-rows: minmax(0, 1fr);
}

.develop-top {
  display: grid;
  gap: var(--space-2);
  flex-shrink: 0;
}

.top-bar {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: var(--space-4);
  flex-shrink: 0;
}

.top-bar__folder {
  flex: 1;
  max-width: 560px;
}

.top-bar__actions {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-shrink: 0;
}

.photo-count {
  font-size: 13px;
  color: var(--text-muted);
}

.select-all-btn,
.folder-done-btn,
.folder-change-btn {
  min-height: 40px;
  height: 40px;
  padding: 0 var(--space-3);
  font-family: var(--font-label);
  box-sizing: border-box;
  flex-shrink: 0;
  white-space: nowrap;
}

.topbar-folder-chip {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-width: 0;
  max-width: 100%;
}

.topbar-folder-chip--inline {
  justify-content: flex-end;
  flex-shrink: 0;
}

.topbar-folder-chip__name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 13px;
  color: var(--text-muted);
}

.workspace {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 12px var(--settings-width, 360px);
  grid-template-rows: minmax(0, 1fr) 132px;
  column-gap: 0;
  row-gap: var(--space-3);
  align-items: stretch;
  padding: var(--space-3) var(--space-3) var(--space-3) 0;
  /* Inside App.vue, row 2 of .develop-page has definite height so max-height: 100%
   * clamps .workspace cleanly with no .content overflow; standalone in a harness
   * with indefinite root height, max-height: 100% is none and calc(100vh - 96px) holds. */
  min-height: 0;
  height: calc(100vh - 96px);
  max-height: 100%;
  width: 100%;
  box-sizing: border-box;
}

.preview-panel {
  grid-column: 1;
  grid-row: 1;
  min-width: 0;
  min-height: 0;
  height: 100%;
  display: flex;
  flex-direction: column;
}

.preview-box {
  padding: 0 var(--space-3);
  background: var(--void);
  display: flex;
  flex-direction: column;
  gap: var(--space-2);
  min-height: 0;
  height: 100%;
  box-sizing: border-box;
}

.preview-header {
  display: flex;
  justify-content: space-between;
  align-items: center;
  font-size: 12px;
  min-height: 40px;
  flex-shrink: 0;
}

.shot-caption {
  margin: 0;
  font-size: 12px;
  color: var(--text-muted);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  flex-shrink: 0;
}

.preview-header-actions {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.preview-enlarge-btn,
.preview-histogram-btn {
  min-height: 40px;
  height: 40px;
  padding: 0 var(--space-3);
  font-family: var(--font-label);
  font-size: 13px;
}

.preview-histogram-btn.active {
  color: var(--accent);
  border: var(--border-active);
}

.preview-title {
  color: var(--text);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.preview-loading {
  color: var(--accent);
}

.preview-display {
  position: relative;
  width: 100%;
  flex: 1;
  min-height: 0;
  background: var(--void);
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: var(--radius-none);
  overflow: hidden;
  box-sizing: border-box;
}

.preview-display__histogram {
  position: absolute;
  top: var(--space-3);
  right: var(--space-3);
  width: 280px;
  z-index: var(--z-status);
}

.preview-frame {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  max-width: 100%;
  max-height: 100%;
  min-width: 0;
  min-height: 0;
}

.preview-img {
  display: block;
  width: 100%;
  height: 100%;
  object-fit: contain;
  border-radius: var(--radius-none);
}

.crop-mark {
  position: absolute;
  width: 14px;
  height: 14px;
  pointer-events: none;
}

.crop-mark--tl {
  top: 0;
  left: 0;
  border-top: 1px solid var(--text-muted);
  border-left: 1px solid var(--text-muted);
}

.crop-mark--tr {
  top: 0;
  right: 0;
  border-top: 1px solid var(--text-muted);
  border-right: 1px solid var(--text-muted);
}

.crop-mark--bl {
  bottom: 0;
  left: 0;
  border-bottom: 1px solid var(--text-muted);
  border-left: 1px solid var(--text-muted);
}

.crop-mark--br {
  bottom: 0;
  right: 0;
  border-bottom: 1px solid var(--text-muted);
  border-right: 1px solid var(--text-muted);
}

.develop-settings-divider {
  grid-column: 2;
  grid-row: 1;
  width: 12px;
  cursor: col-resize;
  align-self: stretch;
  display: flex;
  justify-content: center;
  align-items: stretch;
  user-select: none;
  touch-action: none;
  outline: none;
}

.develop-settings-divider::after {
  content: ;
  width: 1px;
  height: 100%;
  background: var(--grid);
  transition: background var(--dur-fast) var(--ease);
}

.develop-settings-divider:hover::after,
.develop-settings-divider:focus::after,
.develop-settings-divider:focus-visible::after {
  background: var(--accent);
}

.workspace-filmstrip {
  grid-column: 1 / 3;
  grid-row: 2;
  height: 132px;
  min-height: 132px;
  max-height: 132px;
  min-width: 0;
}

.controls-panel {
  grid-column: 3;
  grid-row: 1 / 3;
  display: flex;
  flex-direction: column;
  gap: var(--space-3);
  padding: var(--space-3);
  height: 100%;
  max-height: 100%;
  min-height: 0;
  overflow: hidden;
  box-sizing: border-box;
}

.inspector-tabs {
  flex-shrink: 0;
}

.inspector-tabs :deep(.segmented) {
  display: flex;
  width: 100%;
}

.inspector-tabs :deep(.segmented__option) {
  min-height: 40px;
  height: 40px;
}

.inspector-panel {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  display: grid;
  grid-auto-rows: max-content;
  align-content: start;
  gap: var(--space-3);
  padding-right: var(--space-1);
}

.film-card {
  padding: var(--space-3);
  display: grid;
  gap: var(--space-1);
}

.film-card__name {
  font-family: var(--font-label);
  font-size: 18px;
  color: var(--text-heading);
  line-height: 1.2;
}

.film-card__meta,
.film-card__print,
.film-card__tungsten {
  font-size: 13px;
  color: var(--text-muted);
}

.film-credit-line {
  font-size: 11px;
  margin-top: var(--space-1);
}

.controls-footer {
  flex-shrink: 0;
  margin-top: auto;
  border-top: var(--border-hair);
  padding-top: var(--space-3);
  display: grid;
  gap: var(--space-2);
  position: relative;
  z-index: calc(var(--z-status) + 1); /* above the details drawer */
}

.preview-empty,
.preview-error {
  font-size: 12px;
  padding: var(--space-3);
  text-align: center;
}

.preview-error {
  color: var(--danger);
}

.adjustments-box,
.output-box {
  padding: var(--space-3);
  display: grid;
  gap: var(--space-3);
}

.adjustments-box.disabled {
  opacity: 0.5;
  pointer-events: none;
}

.selection-summary {
  font-size: 12px;
  color: var(--text-muted);
}

.control-row {
  display: grid;
  gap: var(--space-1);
}

.control-group {
  display: grid;
  gap: var(--space-2);
  padding-top: var(--space-2);
  border-top: var(--border-hair);
}

.control-label {
  font-family: var(--font-label);
  font-size: 13px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--text-muted);
}

.box-title {
  font-family: var(--font-label);
  font-size: 13px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--text-muted);
  margin: 0;
}

.control-hint {
  font-size: 11px;
}

.look-select,
.grain-select {
  min-height: 40px;
  padding: 0 var(--space-2);
  background: var(--bg);
  color: var(--text);
  border: var(--border-hair);
  border-radius: var(--radius-sm);
  font-family: var(--font-mono);
  font-size: 12px;
}

.slider-val {
  color: var(--text);
}

.checkbox-label {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  font-size: 12px;
  cursor: pointer;
  min-height: 40px;
  user-select: none;
}

.checkbox-label input[type="checkbox"] {
  width: 18px;
  height: 18px;
  accent-color: var(--accent);
}

.save-lut-row {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}

.save-lut-row input[type="checkbox"] {
  width: 18px;
  height: 18px;
  accent-color: var(--accent);
}

.save-lut-feedback {
  font-size: 11px;
  color: var(--accent);
  word-break: break-all;
}

.format-options {
  display: flex;
  gap: var(--space-4);
  flex-wrap: wrap;
}

.format-option {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-height: 40px;
  cursor: pointer;
  font-size: 13px;
}

.quality-row {
  display: flex;
  align-items: center;
  gap: var(--space-3);
}

.quality-row label {
  color: var(--text-muted);
  white-space: nowrap;
  flex-shrink: 0;
}

.quality-input {
  font-variant-numeric: tabular-nums;
  min-width: 0;
}

.quality-slider {
  flex: 1;
}

.scale-row {
  display: grid;
  grid-template-columns: auto 1fr auto;
  align-items: center;
  gap: var(--space-2);
}

.scale-label {
  font-size: 12px;
  color: var(--text-muted);
}

.scale-input {
  min-height: 40px;
  height: 40px;
  padding: 0 var(--space-2);
  background: var(--bg);
  color: var(--text);
  border: var(--border-hair);
  border-radius: var(--radius-sm);
  font-size: 13px;
  width: 100px;
  box-sizing: border-box;
}

.scale-unit {
  font-size: 12px;
  color: var(--text-muted);
}

.destination-note {
  font-size: 11px;
  word-break: break-all;
}

.destination-note code {
  color: var(--text);
}

.scope-toggle {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-2) var(--space-3);
}

.action-buttons {
  display: flex;
  gap: var(--space-3);
}

.scope-option {
  display: flex;
  align-items: center;
  gap: var(--space-2);
  min-height: 40px;
  cursor: pointer;
  font-size: 13px;
  user-select: none;
}

.error-banner,
.error-line {
  color: var(--danger);
  font-size: 12px;
}

.error-banner {
  padding: var(--space-2) var(--space-3);
  border: 1px solid var(--danger);
  background: rgba(255, 75, 75, 0.05);
}

.muted-note {
  font-size: 13px;
  color: var(--text-muted);
  padding: var(--space-2) 0;
}

.preview-overlay {
  position: fixed;
  inset: 0;
  z-index: var(--z-modal);
  background: rgba(0, 0, 0, 0.9);
  display: flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}

.preview-overlay-img {
  width: 100vw;
  height: 100vh;
  object-fit: contain;
  cursor: pointer;
}

.preview-overlay-close {
  position: absolute;
  top: var(--space-4);
  right: var(--space-4);
  min-height: 40px;
  height: 40px;
  padding: 0 var(--space-3);
  font-family: var(--font-label);
  font-size: 13px;
  z-index: 1;
}

.button-row {
  display: flex;
  gap: var(--space-3);
}

.dry-run-btn,
.run-btn {
  flex: 1;
  min-height: 40px;
  height: 40px;
  font-family: var(--font-label);
  font-size: 13px;
}

.gate-explanation {
  font-size: 12px;
  color: var(--accent);
  padding: var(--space-2);
  background: var(--bg);
  border: var(--border-hair);
  border-radius: var(--radius-md);
}

.gate-explanation p {
  margin: 0;
}

.review-section {
  display: grid;
  gap: var(--space-3);
  padding: var(--space-3);
  border: var(--border-hair);
  border-radius: var(--radius-md);
  background: var(--bg-panel);
}

.review-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.review-head h2 {
  font-family: var(--font-label);
  font-size: 14px;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  margin: 0;
}

.badge {
  font-size: 11px;
  padding: 2px var(--space-2);
  background: var(--accent);
  color: var(--bg);
  border-radius: var(--radius-pill);
  font-family: var(--font-label);
}

.rule-box {
  display: grid;
  gap: var(--space-1);
  padding: var(--space-2);
  background: var(--bg);
  border: var(--border-hair);
  border-radius: var(--radius-md);
  font-size: 12px;
}

.rule-line {
  margin: 0;
}

.rule-line code {
  color: var(--text);
}

.skipped-section {
  display: grid;
  gap: var(--space-2);
}

.skipped-section h3 {
  font-size: 12px;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  margin: 0;
  color: var(--accent);
}

.skipped-list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  gap: 2px;
  font-size: 12px;
}

.skipped-row {
  display: flex;
  gap: var(--space-2);
  padding: 2px 0;
}

.skipped-file {
  color: var(--text);
}

.skipped-reason {
  color: var(--text-muted);
}

.job-section {
  display: grid;
  gap: var(--space-2);
}
</style>

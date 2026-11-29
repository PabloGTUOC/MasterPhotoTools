<script setup lang="ts">
/**
 * The review grid: one row per shot, with a status chip per check (Phase 13).
 *
 * **Transport-free.** Rows in, events out, no `@host/api` import — which is what
 * lets it be rendered by whichever build has the shots, and measured standalone
 * against four hundred of them.
 *
 * **Windowed.** Only the rows near the viewport are in the DOM. A 24–45 MP
 * camera fails the resolution check on virtually every frame, so a full card is
 * four hundred *failing* rows, each with several chips — and the acceptance
 * criterion is that it stays responsive, not that it renders at all. Filtering
 * four hundred rows should not cost four hundred component teardowns.
 */
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import type { Check, ShotRow, ShotVerdict } from '@phototools/shared';

const props = defineProps<{
  shots: ShotRow[];
  /** Verdicts by stem. A shot with none has not been validated yet. */
  verdicts: Record<string, ShotVerdict>;
  /** Show only shots carrying this failure class; empty shows everything. */
  filter?: string;
  /** Rendered height of one row, in pixels. Must match the CSS. */
  rowHeight?: number;
}>();

const ROW_HEIGHT = () => props.rowHeight ?? 44;

/** How many rows to render beyond the viewport, above and below. */
const OVERSCAN = 8;

const viewport = ref<HTMLElement | null>(null);
const scrollTop = ref(0);
const viewportHeight = ref(0);

const visible = computed(() => {
  if (!props.filter) return props.shots;
  return props.shots.filter((shot) =>
    (props.verdicts[shot.stem]?.checks ?? []).some(
      (check) => check.failure === props.filter,
    ),
  );
});

/** The slice of `visible` that is actually built into DOM. */
const window_ = computed(() => {
  const height = ROW_HEIGHT();
  const total = visible.value.length;
  if (viewportHeight.value === 0) {
    // Before the first measurement, render a screenful rather than nothing —
    // otherwise a grid that is never scrolled shows an empty table.
    return { start: 0, rows: visible.value.slice(0, 30) };
  }
  const start = Math.max(0, Math.floor(scrollTop.value / height) - OVERSCAN);
  const count = Math.ceil(viewportHeight.value / height) + OVERSCAN * 2;
  return { start, rows: visible.value.slice(start, Math.min(total, start + count)) };
});

function onScroll(event: Event) {
  scrollTop.value = (event.target as HTMLElement).scrollTop;
}

let observer: ResizeObserver | null = null;

onMounted(() => {
  const element = viewport.value;
  if (!element) return;
  viewportHeight.value = element.clientHeight;
  if (typeof ResizeObserver !== 'undefined') {
    observer = new ResizeObserver(() => {
      viewportHeight.value = element.clientHeight;
    });
    observer.observe(element);
  }
});

onUnmounted(() => observer?.disconnect());

// A filter change can leave the scroll position past the end of a shorter list,
// which would show an empty window over a non-empty result.
watch(visible, () => {
  if (viewport.value && scrollTop.value > visible.value.length * ROW_HEIGHT()) {
    viewport.value.scrollTop = 0;
    scrollTop.value = 0;
  }
});

/** How the shot's files pair up (F11). */
function pairing(shot: ShotRow): string {
  if (shot.asset_count > 1) return 'RAW + JPEG';
  return shot.needs_derivation ? 'RAW only' : 'JPEG';
}

function megapixels(shot: ShotRow): string {
  return shot.megapixels > 0 ? `${shot.megapixels.toFixed(1)} MP` : '—';
}

function size(shot: ShotRow): string {
  const mb = shot.bytes / (1024 * 1024);
  return mb >= 1 ? `${mb.toFixed(1)} MB` : `${Math.round(shot.bytes / 1024)} KB`;
}

function captured(shot: ShotRow): string {
  // The scan reports a naive local datetime; only the date and minute matter
  // here, and the seconds are noise in a four-hundred-row table.
  return shot.capture ? shot.capture.replace('T', ' ').slice(0, 16) : 'no date';
}

function checksOf(shot: ShotRow): Check[] {
  return props.verdicts[shot.stem]?.checks ?? [];
}

function hasFailure(shot: ShotRow): boolean {
  return checksOf(shot).some((c) => c.status === 'fail');
}

/** A short label for a chip. The rule name, not the whole detail. */
function chipLabel(check: Check): string {
  return check.rule.replace(/([a-z])([A-Z])/g, '$1 $2').toLowerCase();
}

/**
 * A mark carrying the verdict, so colour is not the only thing that does.
 *
 * Red against teal at chip size is not a distinction everybody can make, and a
 * review screen whose entire meaning is "which of these failed" cannot put that
 * meaning in a hue alone.
 */
function chipMark(check: Check): string {
  switch (check.status) {
    case 'pass':
      return '\u2713';
    case 'fail':
      return '\u2715';
    case 'warn':
      return '!';
    default:
      return '\u00b7';
  }
}

/** What a screen reader should hear instead of the mark. */
function chipStatusWord(check: Check): string {
  return check.status === 'pending' ? 'not yet checked' : check.status;
}

defineExpose({ visibleCount: () => visible.value.length });
</script>

<template>
  <div class="grid">
    <div class="head" role="row">
      <span role="columnheader">Shot</span>
      <span role="columnheader">Files</span>
      <span role="columnheader">Captured</span>
      <span role="columnheader" class="num">Pixels</span>
      <span role="columnheader" class="num">Size</span>
      <span role="columnheader" class="checks-col">Checks</span>
    </div>

    <div
      ref="viewport"
      class="viewport"
      role="rowgroup"
      :aria-rowcount="visible.length"
      data-testid="shot-viewport"
      @scroll.passive="onScroll"
    >
      <!-- A spacer of the full height, so the scrollbar reflects the whole
           card rather than only the rows currently built. -->
      <div class="spacer" :style="{ height: `${visible.length * ROW_HEIGHT()}px` }">
        <div
          class="rows"
          :style="{ transform: `translateY(${window_.start * ROW_HEIGHT()}px)` }"
        >
          <div
            v-for="shot in window_.rows"
            :key="shot.stem"
            class="row"
            role="row"
            data-testid="shot-row"
            :data-failed="hasFailure(shot) ? 'true' : undefined"
            :style="{ height: `${ROW_HEIGHT()}px` }"
          >
            <span class="stem" role="cell">{{ shot.stem }}</span>
            <span class="muted small" role="cell">{{ pairing(shot) }}</span>
            <span class="mono small" role="cell">{{ captured(shot) }}</span>
            <span class="mono small num" role="cell">{{ megapixels(shot) }}</span>
            <span class="mono small num" role="cell">{{ size(shot) }}</span>
            <span class="chips checks-col" role="cell">
              <span
                v-for="check in checksOf(shot)"
                :key="check.rule"
                class="chip"
                :data-status="check.status"
                :title="check.detail"
              >
                <span class="mark" aria-hidden="true">{{ chipMark(check) }}</span>
                <span class="sr-only">{{ chipStatusWord(check) }}:</span>
                {{ chipLabel(check) }}
              </span>
              <span v-if="!checksOf(shot).length" class="muted small">not checked</span>
            </span>
          </div>
        </div>
      </div>

      <p v-if="!visible.length" class="empty muted">
        No shots match this filter.
      </p>
    </div>
  </div>
</template>

<style scoped>
.grid {
  border: var(--border-hair);
  border-radius: var(--radius-none);
  overflow: hidden;
  background: var(--bg-elevated);
}

.head,
.row {
  display: grid;
  /* The stem and the chips take the slack; the measurements are fixed so the
     columns do not shift as rows scroll into view. */
  grid-template-columns: minmax(90px, 1fr) 84px 132px 68px 74px minmax(120px, 1.4fr);
  gap: var(--space-2);
  align-items: center;
  padding: 0 var(--space-3);
}

.head {
  height: 38px;
  background: var(--bg-panel);
  border-bottom: var(--border-hair);
  font-family: var(--font-label);
  font-size: 12px;
  text-transform: uppercase;
  letter-spacing: 0.12em;
  color: var(--text-muted);
}

.viewport {
  /* Bounded, so the window has something to be a window onto. */
  max-height: 60vh;
  overflow-y: auto;
  overflow-x: auto;
  position: relative;
}

.spacer {
  position: relative;
}
.rows {
  position: absolute;
  top: 0;
  left: 0;
  right: 0;
}

.row {
  border-bottom: var(--border-hair);
  font-family: var(--font-body);
  font-size: 13px;
  /* The marker for the row under the cursor. Transparent rather than absent so
     the text does not shift left by 2px on hover. */
  box-shadow: inset 2px 0 0 transparent;
}
.row[data-failed='true'] {
  box-shadow: inset 2px 0 0 var(--danger);
}
.row:hover {
  background: var(--bg-panel);
  box-shadow: inset 2px 0 0 var(--accent);
}
.row[data-failed='true']:hover {
  box-shadow: inset 2px 0 0 var(--danger);
}

/* Every cell is one line. The window's arithmetic assumes a fixed row height,
   so a wrapping date would put the rows out of step with the spacer that gives
   the scrollbar its length. */
.row > * {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.row:last-child {
  border-bottom: none;
}

.stem {
  font-weight: 500;
  color: var(--text-heading);
  white-space: nowrap;
}
.mono {
  font-family: var(--font-body);
  font-variant-numeric: tabular-nums;
}
.num {
  text-align: right;
  font-variant-numeric: tabular-nums;
}
.checks-col {
  padding-left: var(--space-3);
}
.small {
  font-size: 12px;
  color: var(--text-muted);
}

/* --- verdict chips -------------------------------------------------------
 * A review screen whose whole meaning is "which of these failed" cannot put
 * that meaning in a hue alone, so each carries a mark as well: ✓, ✕ or !.
 * MV-13.5 is the check that they are legible at this size on a real display.
 *
 * No glow here, deliberately (§2.3): at 11px it smears the glyph that carries
 * the meaning. */
.chips {
  display: flex;
  gap: var(--space-1);
  flex-wrap: nowrap;
  overflow: hidden;
}

.chip {
  display: inline-flex;
  align-items: baseline;
  gap: var(--space-1);
  font-family: var(--font-label);
  font-size: 11px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  padding: 2px var(--space-2);
  border-radius: var(--radius-pill);
  border: 1px solid var(--border);
  background: var(--bg-panel);
  color: var(--text-muted);
  white-space: nowrap;
}

.mark {
  font-family: var(--font-body);
  font-weight: 700;
  /* The mark is the meaning; it holds its size even as the label ellipses. */
  flex: 0 0 auto;
}

.sr-only {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0 0 0 0);
  white-space: nowrap;
  border: 0;
}

.chip[data-status='pass'] {
  color: var(--text-disabled);
  border-color: transparent;
  background: transparent;
}
.chip[data-status='warn'] {
  color: var(--accent-warm);
  border-color: var(--accent-warm);
}
.chip[data-status='fail'] {
  color: var(--danger);
  border-color: var(--danger);
}

.empty {
  padding: var(--space-5) var(--space-3);
  text-align: center;
}

/* Narrow screens drop the measurements a phone cannot usefully read, keeping
   the shot, its date and its verdicts. */
@media (max-width: 560px) {
  .head,
  .row {
    grid-template-columns: minmax(80px, 1fr) 108px minmax(96px, 1fr);
  }
  .head > :nth-child(2),
  .row > :nth-child(2),
  .head > :nth-child(4),
  .row > :nth-child(4),
  .head > :nth-child(5),
  .row > :nth-child(5) {
    display: none;
  }
}
</style>

<script setup lang="ts">
/**
 * Photographic adjustment slider with double-click reset and numeric entry (ED-7).
 *
 * Transport-free: props in, events out, never `@host/api`.
 *
 * Controls:
 * - Double-click the label or the slider itself resets value to defaultValue (exact 0.0
 *   identity by default). The slider is where the hand already is after a drag; making
 *   the person travel to a small label to undo it was the slower of the two gestures.
 *   The first click of the pair may move the value to where it landed; the reset that
 *   follows makes that harmless.
 * - Range slider emits `update:modelValue` while scrubbing (drag proxy) and `change` on release (settle proxy).
 * - Number field provides exact keyboard entry with 16px font to prevent mobile zoom and >= 40px touch target.
 */
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    modelValue?: number;
    label: string;
    min: number;
    max: number;
    step?: number;
    unit?: string;
    defaultValue?: number;
    disabled?: boolean;
    testId?: string;
    tag?: string;
    markerValue?: number;
    title?: string;
    track?: 'fill' | 'temperature' | 'tint';
  }>(),
  {
    modelValue: 0,
    step: 1,
    unit: '',
    defaultValue: 0,
    disabled: false,
    testId: undefined,
    tag: undefined,
    markerValue: undefined,
    title: undefined,
    track: 'fill',
  },
);

const progressPct = computed(() => {
  if (props.max <= props.min) return '0%';
  const clamped = Math.min(props.max, Math.max(props.min, props.modelValue));
  const pct = ((clamped - props.min) / (props.max - props.min)) * 100;
  return `${pct.toFixed(2)}%`;
});

const isChanged = computed(() => Math.abs(props.modelValue - props.defaultValue) > 1e-6);

const markerLeft = computed(() => {
  if (props.markerValue == null || props.max <= props.min) return null;
  const clamped = Math.min(props.max, Math.max(props.min, props.markerValue));
  const pct = ((clamped - props.min) / (props.max - props.min)) * 100;
  return `${pct.toFixed(2)}%`;
});

const emit = defineEmits<{
  'update:modelValue': [value: number];
  change: [value: number];
}>();

const formattedValue = computed(() => {
  const decimals = props.step < 1 ? 1 : 0;
  return Number(props.modelValue).toFixed(decimals);
});

function onSliderInput(e: Event) {
  const val = parseFloat((e.target as HTMLInputElement).value);
  if (!Number.isNaN(val)) {
    emit('update:modelValue', val);
  }
}

function onSliderChange(e: Event) {
  const val = parseFloat((e.target as HTMLInputElement).value);
  if (!Number.isNaN(val)) {
    emit('change', val);
  }
}

function onNumberInput(e: Event) {
  const val = parseFloat((e.target as HTMLInputElement).value);
  if (!Number.isNaN(val)) {
    emit('update:modelValue', val);
  }
}

function onNumberChange(e: Event) {
  const val = parseFloat((e.target as HTMLInputElement).value);
  if (!Number.isNaN(val)) {
    emit('change', val);
  }
}

function resetToDefault() {
  if (props.disabled) return;
  emit('update:modelValue', props.defaultValue);
  emit('change', props.defaultValue);
}
</script>

<template>
  <div
    class="adjustment-slider"
    :class="{ 'adjustment-slider--disabled': props.disabled }"
    :title="props.title"
  >
    <div class="adjustment-slider__header">
      <span
        class="adjustment-slider__label"
        role="button"
        tabindex="0"
        :title="`Double-click to reset to ${props.defaultValue}`"
        :data-testid="props.testId ? `${props.testId}-label` : undefined"
        @dblclick="resetToDefault"
        @keydown.enter="resetToDefault"
      >
        {{ props.label }}
      </span>
      <span
        v-if="props.tag"
        class="adjustment-slider__tag"
        :data-testid="props.testId ? `${props.testId}-tag` : undefined"
      >
        {{ props.tag }}
      </span>
      <span v-if="props.unit" class="adjustment-slider__unit">{{ props.unit }}</span>
    </div>

    <div class="adjustment-slider__controls">
      <div class="adjustment-slider__range-wrap">
        <span
          v-if="markerLeft !== null"
          class="adjustment-slider__marker"
          :style="{ left: markerLeft }"
          :data-testid="props.testId ? `${props.testId}-marker` : undefined"
          aria-hidden="true"
        />
        <input
          type="range"
          class="adjustment-slider__range"
          :class="`adjustment-slider__range--${props.track}`"
          :style="{ '--slider-progress': progressPct }"
          :value="props.modelValue"
          :min="props.min"
          :max="props.max"
          :step="props.step"
          :disabled="props.disabled"
          :data-testid="props.testId ? `${props.testId}-slider` : undefined"
          :title="props.title ?? `Double-click to reset to ${props.defaultValue}`"
          @dblclick="resetToDefault"
          @input="onSliderInput"
          @change="onSliderChange"
        />
      </div>

      <input
        type="number"
        class="adjustment-slider__number"
        :class="{ 'is-changed': isChanged }"
        :value="formattedValue"
        :min="props.min"
        :max="props.max"
        :step="props.step"
        :disabled="props.disabled"
        :data-testid="props.testId ? `${props.testId}-number` : undefined"
        @input="onNumberInput"
        @change="onNumberChange"
      />
    </div>
  </div>
</template>

<style scoped>
.adjustment-slider {
  display: grid;
  gap: var(--space-1);
}

.adjustment-slider--disabled {
  opacity: 0.5;
  pointer-events: none;
}

.adjustment-slider__header {
  display: flex;
  justify-content: space-between;
  align-items: center;
}

.adjustment-slider__label {
  font-family: var(--font-label);
  font-size: 13px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--text-muted);
  cursor: pointer;
  user-select: none;
  transition: color var(--dur-fast) var(--ease);
}

.adjustment-slider__label:hover {
  color: var(--accent);
}

.adjustment-slider__tag {
  margin-left: auto;
  padding: 1px var(--space-1);
  border: var(--border-hair);
  border-radius: var(--radius-sm);
  font-family: var(--font-label);
  font-size: 11px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--text-muted);
}

.adjustment-slider__unit {
  font-family: var(--font-body);
  font-size: 11px;
  color: var(--text-disabled);
}

.adjustment-slider__controls {
  display: grid;
  grid-template-columns: 1fr 76px;
  gap: var(--space-2);
  align-items: center;
}

.adjustment-slider__range-wrap {
  position: relative;
  display: flex;
  align-items: center;
  width: 100%;
}

.adjustment-slider__marker {
  position: absolute;
  top: 50%;
  width: 2px;
  height: 10px;
  transform: translate(-50%, -50%);
  background: var(--text-muted);
  border-radius: var(--radius-pill);
  pointer-events: none;
  z-index: 0;
}

.adjustment-slider__range {
  --slider-track-size: 4px;
  --slider-thumb-size: 16px;
  position: relative;
  z-index: 1;
  -webkit-appearance: none;
  appearance: none;
  width: 100%;
  height: 44px;
  min-height: 44px;
  background: transparent;
  border: 0;
  border-radius: 0;
  cursor: pointer;
  margin: 0;
  padding: 0;
}

/* WebKit/Blink track and thumb (separate rules from Firefox so neither drops the other). */
.adjustment-slider__range::-webkit-slider-runnable-track {
  height: var(--slider-track-size);
  border: 0;
  border-radius: var(--radius-pill);
  background: linear-gradient(
    to right,
    var(--accent) 0%,
    var(--accent) var(--slider-progress, 0%),
    var(--border) var(--slider-progress, 0%),
    var(--border) 100%
  );
}

.adjustment-slider__range--temperature::-webkit-slider-runnable-track {
  background: var(--track-temperature);
}

.adjustment-slider__range--tint::-webkit-slider-runnable-track {
  background: var(--track-tint);
}

.adjustment-slider__range::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: var(--slider-thumb-size);
  height: var(--slider-thumb-size);
  margin-top: calc((var(--slider-track-size) - var(--slider-thumb-size)) / 2);
  border: 2px solid var(--bg);
  border-radius: 50%;
  background: var(--white);
  box-sizing: border-box;
}

/* Firefox track, fill and thumb. */
.adjustment-slider__range::-moz-range-track {
  height: var(--slider-track-size);
  border: 0;
  border-radius: var(--radius-pill);
  background: var(--border);
}

.adjustment-slider__range::-moz-range-progress {
  height: var(--slider-track-size);
  border-radius: var(--radius-pill);
  background: var(--accent);
}

.adjustment-slider__range--temperature::-moz-range-track {
  background: var(--track-temperature);
}

.adjustment-slider__range--tint::-moz-range-track {
  background: var(--track-tint);
}

.adjustment-slider__range--temperature::-moz-range-progress,
.adjustment-slider__range--tint::-moz-range-progress {
  background: transparent;
}

.adjustment-slider__range::-moz-range-thumb {
  width: var(--slider-thumb-size);
  height: var(--slider-thumb-size);
  border: 2px solid var(--bg);
  border-radius: 50%;
  background: var(--white);
  box-sizing: border-box;
}

.adjustment-slider__range:focus-visible {
  outline: 1px solid var(--focus-ring);
  outline-offset: 2px;
}

.adjustment-slider__number {
  width: 100%;
  min-height: 44px;
  height: 44px;
  font-family: var(--font-body);
  font-size: 16px;
  font-variant-numeric: tabular-nums;
  padding: var(--space-2) var(--space-2);
  border: var(--border-hair);
  border-radius: var(--radius-sm);
  background: var(--bg-panel);
  color: var(--text);
  text-align: right;
  -moz-appearance: textfield;
}

.adjustment-slider__number.is-changed {
  color: var(--changed);
  text-decoration: underline;
  text-underline-offset: 3px;
}
</style>

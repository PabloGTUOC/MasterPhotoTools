<script setup lang="ts">
/**
 * Pill segmented control for mutually exclusive choices or tab panels (QL-3a).
 *
 * Transport-free: props in, events out, never `@host/api`.
 *
 * Accessibility:
 * - Renders `role="radiogroup"` with `role="radio"` buttons by default, or
 *   `role="tablist"` with `role="tab"` buttons when `role="tabs"`.
 * - Roving tabindex puts the active option in the Tab order; Left/Right and
 *   Up/Down arrow keys (plus Home/End) move focus and selection across
 *   non-disabled options.
 * - `size="md"` keeps every option at least 40 px tall for the web app's touch
 *   target rule; `size="sm"` uses 32 px for Rollchrome's desktop-only chrome.
 */
import { computed, ref } from 'vue';

export interface SegmentedOption {
  value: string;
  label: string;
  disabled?: boolean;
  title?: string;
}

const props = withDefaults(
  defineProps<{
    options: SegmentedOption[];
    modelValue: string;
    label: string;
    role?: 'radio' | 'tabs';
    size?: 'md' | 'sm';
    idPrefix?: string;
  }>(),
  {
    role: 'radio',
    size: 'md',
  },
);

const emit = defineEmits<{
  'update:modelValue': [value: string];
}>();

const buttonRefs = ref<Array<HTMLButtonElement | null>>([]);

const isTabs = computed(() => props.role === 'tabs');
const groupRole = computed(() => (isTabs.value ? 'tablist' : 'radiogroup'));
const itemRole = computed(() => (isTabs.value ? 'tab' : 'radio'));

const tabbableIndex = computed(() => {
  const activeIdx = props.options.findIndex(
    (opt) => opt.value === props.modelValue && !opt.disabled,
  );
  if (activeIdx >= 0) return activeIdx;
  const firstEnabled = props.options.findIndex((opt) => !opt.disabled);
  return firstEnabled >= 0 ? firstEnabled : 0;
});

function setButtonRef(el: unknown, index: number) {
  buttonRefs.value[index] = el instanceof HTMLButtonElement ? el : null;
}

function selectOption(option: SegmentedOption) {
  if (option.disabled) return;
  if (option.value !== props.modelValue) {
    emit('update:modelValue', option.value);
  }
}

function moveSelection(fromIndex: number, step: 1 | -1 | 'first' | 'last') {
  const count = props.options.length;
  if (count === 0) return;

  let targetIdx = -1;
  if (step === 'first') {
    targetIdx = props.options.findIndex((opt) => !opt.disabled);
  } else if (step === 'last') {
    for (let i = count - 1; i >= 0; i--) {
      if (!props.options[i]?.disabled) {
        targetIdx = i;
        break;
      }
    }
  } else {
    for (let offset = 1; offset <= count; offset++) {
      const idx = (fromIndex + step * offset + count) % count;
      if (!props.options[idx]?.disabled) {
        targetIdx = idx;
        break;
      }
    }
  }

  if (targetIdx < 0) return;
  const target = props.options[targetIdx];
  if (!target) return;
  selectOption(target);
  buttonRefs.value[targetIdx]?.focus();
}

function onKeyDown(e: KeyboardEvent, index: number) {
  switch (e.key) {
    case 'ArrowRight':
    case 'ArrowDown':
      e.preventDefault();
      moveSelection(index, 1);
      break;
    case 'ArrowLeft':
    case 'ArrowUp':
      e.preventDefault();
      moveSelection(index, -1);
      break;
    case 'Home':
      e.preventDefault();
      moveSelection(index, 'first');
      break;
    case 'End':
      e.preventDefault();
      moveSelection(index, 'last');
      break;
  }
}
</script>

<template>
  <div
    class="segmented"
    :class="`segmented--${props.size}`"
    :role="groupRole"
    :aria-label="props.label"
  >
    <button
      v-for="(option, index) in props.options"
      :key="option.value"
      :ref="(el) => setButtonRef(el, index)"
      :id="props.idPrefix ? `${props.idPrefix}-${option.value}` : undefined"
      type="button"
      class="segmented__option"
      :class="{ 'is-active': option.value === props.modelValue }"
      :role="itemRole"
      :aria-checked="isTabs ? undefined : option.value === props.modelValue"
      :aria-selected="isTabs ? option.value === props.modelValue : undefined"
      :aria-controls="props.idPrefix && isTabs ? `${props.idPrefix}-${option.value}-panel` : undefined"
      :tabindex="index === tabbableIndex ? 0 : -1"
      :disabled="option.disabled"
      :aria-disabled="option.disabled ? 'true' : undefined"
      :title="option.title"
      @click="selectOption(option)"
      @keydown="onKeyDown($event, index)"
    >
      {{ option.label }}
    </button>
  </div>
</template>

<style scoped>
.segmented {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 3px;
  background: var(--bg);
  border: var(--border-hair);
  border-radius: var(--radius-pill);
  box-sizing: border-box;
}

.segmented__option {
  flex: 1 0 auto;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: 0;
  border-radius: var(--radius-pill);
  background: transparent;
  color: var(--text-muted);
  font-family: var(--font-label);
  font-size: 13px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  white-space: nowrap;
  cursor: pointer;
  transition: background var(--dur-fast) var(--ease), color var(--dur-fast) var(--ease);
}

.segmented--md .segmented__option {
  min-height: 40px;
  height: 40px;
  padding: 0 var(--space-4);
}

.segmented--sm .segmented__option {
  min-height: 32px;
  height: 32px;
  padding: 0 var(--space-3);
  font-size: 12px;
}

.segmented__option:hover:not(:disabled):not(.is-active) {
  color: var(--text);
}

.segmented__option.is-active {
  background: var(--accent);
  color: var(--bg);
}

.segmented__option:focus-visible {
  outline: 1px solid var(--focus-ring);
  outline-offset: 2px;
}

.segmented__option:disabled {
  color: var(--text-disabled);
  background: transparent;
  cursor: not-allowed;
}
</style>

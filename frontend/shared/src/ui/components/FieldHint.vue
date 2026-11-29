<script setup lang="ts">
/**
 * Field hint with an optional "Why?" disclosure (UI-14).
 *
 * Transport-free: props in, slot out. Keeps long explanations out of the
 * default form height while preserving the full text one click away.
 */
defineProps<{
  short: string;
}>();
</script>

<template>
  <div class="field-hint">
    <small class="muted field-hint__short">{{ short }}</small>
    <details v-if="$slots.default" class="field-hint__details">
      <summary class="field-hint__summary">Why?</summary>
      <div class="field-hint__body muted">
        <slot />
      </div>
    </details>
  </div>
</template>

<style scoped>
.field-hint {
  display: grid;
  gap: 2px;
}

.field-hint__short {
  display: block;
}

.field-hint__details {
  font-size: 12px;
}

.field-hint__summary {
  display: inline-flex;
  align-items: center;
  min-height: 40px;
  padding: 0 var(--space-1);
  font-family: var(--font-label);
  font-size: 12px;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--text-muted);
  cursor: pointer;
  user-select: none;
  list-style: none;
}

.field-hint__summary::-webkit-details-marker {
  display: none;
}

.field-hint__summary::before {
  content: '▸ ';
  margin-right: 0.3ch;
}

.field-hint__details[open] > .field-hint__summary::before {
  content: '▾ ';
}

.field-hint__summary:hover {
  color: var(--accent);
}

.field-hint__summary:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
}

.field-hint__body {
  padding: var(--space-1) 0 var(--space-1) var(--space-3);
  border-left: 2px solid var(--border-strong);
  font-size: 12px;
  line-height: 1.45;
}
</style>

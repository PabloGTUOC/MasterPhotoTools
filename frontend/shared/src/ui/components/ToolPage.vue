<script setup lang="ts">
/**
 * The scaffold every tool view shares: title, form, the mandatory dry-run
 * confirmation, and job progress.
 *
 * Specification principle 5 — nothing destructive happens without a preview.
 * The apply button is unreachable until a dry run has been reviewed.
 */
import { ref } from 'vue';
import JobProgress from './JobProgress.vue';

const props = defineProps<{
  title: string;
  blurb: string;
  /** Whether this tool has a reviewable dry run. */
  hasPreview?: boolean;
  /** Label for the destructive action. */
  applyLabel?: string;
  busy?: boolean;
}>();

const emit = defineEmits<{
  preview: [];
  apply: [];
}>();

const jobId = ref<string | null>(null);
const reviewed = ref(false);
const failure = ref<string | null>(null);

function setJob(id: string | null) {
  jobId.value = id;
}
function setReviewed(value: boolean) {
  reviewed.value = value;
}
function setFailure(message: string | null) {
  failure.value = message;
}

defineExpose({ setJob, setReviewed, setFailure });
</script>

<template>
  <article class="tool">
    <header class="tool__header">
      <h1>{{ props.title }}</h1>
      <p class="muted">{{ props.blurb }}</p>
    </header>

    <slot name="form" />

    <section class="tool__results" aria-live="polite">
      <p v-if="!failure && !reviewed && !jobId" class="muted tool__empty">
        {{ props.hasPreview ? 'Preview changes to see what would change here.' : 'Progress appears here.' }}
      </p>
      <p v-if="failure" class="error" role="alert">{{ failure }}</p>
      <slot name="preview" />
      <JobProgress :job-id="jobId" />
    </section>

    <footer class="actions">
      <button
        v-if="props.hasPreview"
        type="button"
        class="secondary"
        :disabled="props.busy"
        @click="emit('preview')"
      >
        Preview changes
      </button>
      <button
        type="button"
        class="primary"
        :disabled="props.busy || (props.hasPreview && !reviewed)"
        @click="emit('apply')"
      >
        {{ props.applyLabel ?? 'Run' }}
      </button>
    </footer>

    <p v-if="props.hasPreview && !reviewed" class="muted gate">
      Preview first. Nothing is written until you have seen what would change.
    </p>
  </article>
</template>

<style scoped>
.tool {
  display: grid;
  gap: var(--space-5);
  max-width: 46rem;
}
.tool__results {
  display: grid;
  gap: var(--space-4);
}
.tool__empty {
  display: none;
  font-size: 13px;
}
@media (min-width: 1200px) {
  .tool {
    max-width: 110rem;
    grid-template-columns: minmax(26rem, 40rem) minmax(0, 1fr);
    align-items: start;
    column-gap: var(--space-6);
  }
  .tool > :deep(*) {
    grid-column: 1;
  }
  .tool > .tool__header {
    grid-column: 1 / -1;
    grid-row: 1;
  }
  .tool > .actions {
    position: sticky;
    bottom: 0;
    padding: var(--space-3) 0;
    background: var(--bg);
    border-top: var(--border-hair);
    z-index: 10;
  }
  .tool > .tool__results {
    grid-column: 2;
    grid-row: 2 / span 4;
    position: sticky;
    top: var(--space-4);
    max-height: calc(100dvh - var(--space-6));
    overflow-y: auto;
    padding: var(--space-4);
    border: var(--border-hair);
    border-radius: var(--radius-md);
    background: var(--bg-elevated);
  }
  .tool__empty {
    display: block;
  }
}
/* No font-size here: the display scale in base.css owns headings, and a
   scoped override is how a page ends up off the type scale by accident. */
header {
  display: grid;
  gap: var(--space-2);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: var(--space-3);
}
.gate {
  font-size: 13px;
}
</style>

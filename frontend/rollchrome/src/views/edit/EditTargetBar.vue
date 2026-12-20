<script setup lang="ts">
/**
 * Always-visible target bar above Edit's tool tabs (ML-3).
 *
 * Shows whether Light, Colour and Detail currently edit the whole photograph
 * ("Global") or a selected mask ("Editing mask <name>") with a one-click button
 * to return to Global.
 */
defineProps<{
  maskName: string | null;
}>();

const emit = defineEmits<{
  clear: [];
}>();
</script>

<template>
  <div
    class="edit-target"
    :class="{ 'edit-target--mask': maskName !== null }"
    data-testid="edit-target"
  >
    <template v-if="maskName !== null">
      <span class="edit-target__info">
        <span class="edit-target__prefix">Editing mask</span>
        <strong
          class="edit-target__name"
          data-testid="edit-target-name"
          :title="maskName"
        >{{ maskName }}</strong>
      </span>
      <button
        type="button"
        class="ghost edit-target__global-btn"
        data-testid="edit-target-global"
        title="Return to Global (Esc)"
        @click="emit('clear')"
      >
        Global
      </button>
    </template>
    <span v-else class="edit-target__global-label">Global</span>
  </div>
</template>

<style scoped>
.edit-target {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-2);
  min-height: 36px;
  padding: 2px var(--space-2);
  box-sizing: border-box;
  flex-shrink: 0;
  background: var(--bg-panel);
  border: var(--border-hair);
  border-radius: var(--radius-sm);
  font-family: var(--font-label);
  font-size: 12px;
  letter-spacing: 0.04em;
}

.edit-target--mask {
  border-color: var(--accent);
}

.edit-target__global-label {
  color: var(--text-muted);
  text-transform: uppercase;
}

.edit-target__info {
  display: flex;
  align-items: center;
  gap: var(--space-1);
  min-width: 0;
  flex: 1;
  overflow: hidden;
}

.edit-target__prefix {
  flex-shrink: 0;
  white-space: nowrap;
  color: var(--text-muted);
  text-transform: uppercase;
}

.edit-target__name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  color: var(--accent);
  font-weight: 600;
}

.edit-target__global-btn {
  flex-shrink: 0;
  min-height: 32px;
  height: 32px;
  min-width: 32px;
  padding: 0 var(--space-2);
  box-sizing: border-box;
  font-family: var(--font-label);
  font-size: 12px;
  white-space: nowrap;
}
</style>

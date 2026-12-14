<script setup lang="ts">
/**
 * The Rollchrome shell.
 *
 * Desktop-only (`docs/rollchrome-plan.md`, decision 2): single-photograph
 * non-destructive editing and batch grading, calling `rollchrome-core` and
 * `phototools-core` on this Mac. No server probe and no sync.
 */
import { computed, onMounted, onUnmounted, provide, reactive, ref, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import SegmentedControl, { type SegmentedOption } from '@ui/components/SegmentedControl.vue';
import { STATUS_STRIP, type StatusStripState } from './statusStrip';

const screens: SegmentedOption[] = [
  { value: '/', label: 'Develop' },
  { value: '/edit', label: 'Edit' },
  { value: '/batch', label: 'Batch' },
];

const statusStrip = reactive<StatusStripState>({
  hasDetails: false,
  detailsOpen: false,
  detailsInsetRight: 0,
});
provide(STATUS_STRIP, statusStrip);

const route = useRoute();
const router = useRouter();

const activeScreen = computed(() => {
  if (route.path === '/edit' || route.path === '/batch') return route.path;
  return '/';
});

function onSelectScreen(path: string) {
  if (path !== route.path) {
    void router.push(path);
  }
}

watch(
  () => route.path,
  () => {
    statusStrip.hasDetails = false;
    statusStrip.detailsOpen = false;
    statusStrip.detailsInsetRight = 0;
  },
);

function onKeyDown(e: KeyboardEvent) {
  if (e.key === 'Escape' && statusStrip.detailsOpen) {
    statusStrip.detailsOpen = false;
  }
}

/** The status bar's live clock (§5.8). */
const clock = ref('');
let ticking: number | undefined;
function tick() {
  clock.value = new Date().toTimeString().slice(0, 8);
}

onMounted(() => {
  tick();
  ticking = window.setInterval(tick, 1000);
  window.addEventListener('keydown', onKeyDown);
});
onUnmounted(() => {
  window.clearInterval(ticking);
  window.removeEventListener('keydown', onKeyDown);
});
</script>

<template>
  <div class="shell crt-boot">
    <header class="topbar">
      <div class="brand" title="Rollchrome">
        <span class="brand__name">ROLLCHROME</span>
      </div>

      <nav class="topbar__nav" aria-label="Screens">
        <SegmentedControl
          :model-value="activeScreen"
          :options="screens"
          label="Screens"
          size="sm"
          @update:model-value="onSelectScreen"
        />
      </nav>

      <div id="topbar-context" class="topbar__context"></div>
    </header>

    <div class="main">
      <main class="content">
        <RouterView />
      </main>

      <div
        v-show="statusStrip.detailsOpen"
        id="status-strip-details"
        class="status-strip__details"
        data-testid="status-details"
        :style="{ right: `${statusStrip.detailsInsetRight}px` }"
      ></div>

      <footer
        class="statusbar status-strip"
        :class="{ 'status-strip--expanded': statusStrip.hasDetails }"
      >
        <div id="status-strip-line" class="status-strip__line"></div>
        <div class="status-strip__right">
          <button
            v-if="statusStrip.hasDetails"
            type="button"
            class="secondary status-details-toggle"
            data-testid="status-details-toggle"
            :aria-expanded="statusStrip.detailsOpen"
            @click="statusStrip.detailsOpen = !statusStrip.detailsOpen"
          >
            Details
          </button>
          <span class="statusbar__mid">ROLLCHROME v0.1.0</span>
          <span class="statusbar__right">{{ clock }}</span>
        </div>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.shell {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  height: 100vh;
  overflow: hidden;
}

/* --- top bar (QL-3a): brand left, pill screen switch centred ------------- */

.topbar {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: center;
  gap: var(--space-3);
  min-height: var(--nav-h);
  padding: var(--space-1) var(--space-4);
  border-bottom: var(--border-hair);
  background: var(--bg-elevated);
  box-sizing: border-box;
}

.brand {
  display: inline-flex;
  align-items: center;
  user-select: none;
}

.brand__name {
  font-family: var(--font-ui);
  font-weight: 500;
  font-size: 14px;
  letter-spacing: 0.08em;
  color: var(--text-heading);
}

.topbar__nav {
  display: flex;
  justify-content: center;
}

.topbar__context {
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: var(--space-2);
}

/* --- main column --------------------------------------------------------- */

.main {
  position: relative;
  display: grid;
  grid-template-rows: minmax(0, 1fr) auto;
  min-height: 0;
  min-width: 0;
}

.content {
  min-height: 0;
  height: 100%;
  box-sizing: border-box;
  padding: var(--space-4) var(--space-5) var(--space-5);
  overflow-y: auto;
  display: flex;
  flex-direction: column;
}

/* --- status bar / status strip (§5.8) ------------------------------------- */

.statusbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  min-height: var(--status-h);
  padding: 0 var(--space-4);
  border-top: var(--border-hair);
  background: var(--bg-elevated);
  font-family: var(--font-ui);
  font-size: 12px;
  letter-spacing: 0.1em;
  color: var(--text-muted);
  white-space: nowrap;
  box-sizing: border-box;
}

.status-strip--expanded {
  min-height: 40px;
}

.status-strip__line {
  flex: 1;
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  display: flex;
  align-items: center;
  font-family: var(--font-label);
  font-size: 13px;
  letter-spacing: 0.04em;
}

.status-strip__right {
  display: flex;
  align-items: center;
  gap: var(--space-3);
  flex-shrink: 0;
}

.status-details-toggle {
  min-height: 40px;
  height: 40px;
  padding: 0 var(--space-3);
  font-size: 12px;
  white-space: nowrap;
}

.status-strip__details {
  position: absolute;
  bottom: 40px;
  left: 0;
  right: 0;
  max-height: 40vh;
  overflow-y: auto;
  background: var(--bg-elevated);
  border-top: var(--border-hair);
  z-index: var(--z-status);
  box-sizing: border-box;
}
</style>

<style>
/* Rollchrome global rule: hide browser spin buttons on number inputs (UI-2) */
input[type="number"] {
  -moz-appearance: textfield;
  appearance: textfield;
}

input[type="number"]::-webkit-inner-spin-button,
input[type="number"]::-webkit-outer-spin-button {
  -webkit-appearance: none;
  display: none;
  margin: 0;
}
</style>

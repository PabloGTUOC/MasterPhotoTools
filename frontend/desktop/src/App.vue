<script setup lang="ts">
/**
 * The desktop shell.
 *
 * **Nothing here needs the server.** Reading a card, checking it, copying it to
 * a folder and every tool tab call `core` directly on this machine. The only
 * HTTP the desktop makes is timeline sync, which pulls the phone's positions
 * from the server (`docs/timeline-sync-plan.md`); the card handoff that used to
 * be the other is gone (`docs/rescope-plan.md`, RS-1).
 *
 * It used to carry a reachability probe and a `// SERVER UNREACHABLE //`
 * banner. Warning about a dependency that no longer exists is worse than
 * saying nothing: it trains somebody to ignore a warning that might one day
 * matter. The probe, the banner and the LINKED/LOCAL zone indicator went with
 * it — a zone that can never change is not information.
 */
import { onMounted, onUnmounted, ref } from 'vue';
import AppSidebar from '@ui/components/AppSidebar.vue';
import { sharedToolLinks, stepLabel } from '@ui/routes';
import { desktop } from './api';
import { runSync } from './sync';

/**
 * The sidebar reads as the workflow does. Ingest is step 01 because it is
 * where a card enters, and the shared tools number on from there.
 */
const rawLinks: Array<{ to: string; label: string }> = [
  { to: '/', label: 'Ingest' },
];
for (const link of sharedToolLinks) {
  rawLinks.push({ to: link.to, label: link.label });
}

const links = rawLinks.map((link, index) => ({
  ...link,
  step: stepLabel(index + 1),
}));

/** The status bar's live clock (§5.8). */
const clock = ref('');
let ticking: number | undefined;
function tick() {
  clock.value = new Date().toTimeString().slice(0, 8);
}

/**
 * The timeline sync at startup (`docs/timeline-sync-plan.md`).
 *
 * The Mac drives it — a NAS cannot open a connection to a laptop that is asleep
 * or on another network — and only when the server answers its three-second
 * probe: the application opens whether or not the NAS is there, and never waits
 * for it. The button and the result live in the Timeline tab, where the
 * server's address is set.
 */
onMounted(async () => {
  tick();
  ticking = window.setInterval(tick, 1000);

  // At startup, and only if the server answers its three-second probe: the
  // application opens whether or not the NAS is there, and never waits for it.
  const status = await desktop.serverStatus().catch(() => null);
  if (status?.reachable) await runSync(true);
});
onUnmounted(() => window.clearInterval(ticking));
</script>

<template>
  <div class="shell crt-boot">
    <AppSidebar brand="PHOTOTOOLS" sub="// INGEST" :links="links" />

    <div class="main">
      <main class="content">
        <RouterView />
      </main>

      <footer class="statusbar">
        <span class="statusbar__mid">PHOTOTOOLS v0.1.0</span>
        <span class="statusbar__right">{{ clock }}</span>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.shell {
  display: grid;
  grid-template-columns: 232px 1fr;
  min-height: 100vh;
}


/* --- main column --------------------------------------------------------- */

.main {
  display: grid;
  grid-template-rows: 1fr auto;
  min-height: 100vh;
  min-width: 0;
}

.content {
  padding: var(--space-5) var(--space-6) var(--space-7);
  overflow-y: auto;
}


/* --- status bar (§5.8) ---------------------------------------------------- */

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
}
.statusbar__right {
  font-family: var(--font-label);
  font-size: 13px;
}
</style>

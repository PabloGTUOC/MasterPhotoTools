<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { useRoute } from 'vue-router';
import AppSidebar from '@ui/components/AppSidebar.vue';
import { sharedToolLinks, stepLabel } from '@ui/routes';
import { refreshRoots } from '@ui/useRoots';
import { authReady, initAuth, isConfigured, signIn, signOutOfPhotoTools, user } from './auth';

/**
 * Signing in or out changes the server's answer to "which folders?", and the
 * view on screen asked before. Re-asked here, on the gesture, rather than by
 * watching `user`: that also fires when a session is restored on load, where
 * the view's own request already waited for it and a second one is waste.
 */
async function signInAndRefresh() {
  await signIn();
  refreshRoots();
}
async function signOutAndRefresh() {
  await signOutOfPhotoTools();
  refreshRoots();
}

/**
 * The bar reads as the workflow does, and the numbers are the workflow's own:
 * step 01 is Ingest, which happens on the Mac, so this bar starts at 02. The
 * gap is the point — somebody looking at a phone can see that the first step
 * is not here. Home is the dashboard rather than a step, so it carries no
 * number.
 */
const tabLinks = [
  { to: '/', label: 'Home', step: '' },
  ...sharedToolLinks,
];

const sidebarLinks = [
  { to: '/', label: 'Home', step: stepLabel(1) },
  ...sharedToolLinks,
];

/** The status bar's live clock (§5.8), monospaced and always two digits. */
const clock = ref('');
let ticking: number | undefined;

function tick() {
  clock.value = new Date().toTimeString().slice(0, 8);
}

/** `USER: PABLO` — the local part, uppercased, or the signed-out state. */
const who = computed(() => {
  if (!authReady.value) return '—';
  if (!isConfigured.value) return 'UNCONFIGURED';
  return user.value?.email?.split('@')[0]?.toUpperCase() ?? 'ANONYMOUS';
});

const route = useRoute();
const tabsRef = ref<HTMLElement | null>(null);
const canScrollLeft = ref(false);
const canScrollRight = ref(false);

function updateTabFades() {
  const el = tabsRef.value;
  if (!el) return;
  canScrollLeft.value = el.scrollLeft > 1;
  canScrollRight.value = el.scrollLeft + el.clientWidth < el.scrollWidth - 1;
}

function scrollActiveTab() {
  void nextTick(() => {
    const el = tabsRef.value;
    if (!el) return;
    const active = el.querySelector<HTMLElement>('.router-link-exact-active');
    active?.scrollIntoView({ inline: 'nearest', block: 'nearest' });
    updateTabFades();
  });
}

watch(() => route.path, scrollActiveTab);

onMounted(() => {
  initAuth();
  tick();
  ticking = window.setInterval(tick, 1000);
  scrollActiveTab();
  window.addEventListener('resize', updateTabFades);
});
onUnmounted(() => {
  window.clearInterval(ticking);
  window.removeEventListener('resize', updateTabFades);
});
</script>

<template>
  <div class="shell crt-boot">
    <AppSidebar
      class="desktop-sidebar"
      brand="PHOTOTOOLS"
      sub="// ARCHIVE"
      :links="sidebarLinks"
    >
      <template #footer>
        <div class="session session--sidebar">
          <template v-if="!authReady"><span class="cursor">_</span></template>
          <template v-else-if="!isConfigured">
            <span class="badge badge--warn">NO AUTH</span>
          </template>
          <template v-else-if="user">
            <span class="session__who">{{ user.email }}</span>
            <button type="button" class="ghost" @click="signOutAndRefresh">Sign out</button>
          </template>
          <button v-else type="button" class="primary" @click="signInAndRefresh">Sign in</button>
        </div>
      </template>
    </AppSidebar>

    <header class="topbar">
      <RouterLink to="/" class="brand">
        <span class="brand__text">
          <span class="brand__name">PHOTOTOOLS</span>
          <span class="brand__sub">// ARCHIVE</span>
        </span>
      </RouterLink>

      <div class="session">
        <template v-if="!authReady"><span class="cursor">_</span></template>
        <template v-else-if="!isConfigured">
          <span class="badge badge--warn">NO AUTH</span>
        </template>
        <template v-else-if="user">
          <span class="session__who">{{ user.email }}</span>
          <button type="button" class="ghost" @click="signOutAndRefresh">Sign out</button>
        </template>
        <button v-else type="button" class="primary" @click="signInAndRefresh">Sign in</button>
      </div>
    </header>

    <div class="tabs-wrap" :class="{ 'has-left': canScrollLeft, 'has-right': canScrollRight }">
      <nav ref="tabsRef" class="tabs" aria-label="Tools" @scroll="updateTabFades">
        <RouterLink v-for="link in tabLinks" :key="link.to" :to="link.to" class="tab">
          <span v-if="link.step" class="tab__step">{{ link.step }}</span>{{ link.label }}
        </RouterLink>
      </nav>
    </div>

    <div class="main">
      <main class="content">
        <div v-if="authReady && !isConfigured" class="notice">
          <span class="notice__title">// NO SIGN-IN CONFIGURED //</span>
          <p>This build has no Firebase configuration, so it cannot sign in. Requests are refused
            until these four are set and it is rebuilt:</p>
          <ul class="notice__vars">
            <li>VITE_FIREBASE_API_KEY</li>
            <li>VITE_FIREBASE_AUTH_DOMAIN</li>
            <li>VITE_FIREBASE_PROJECT_ID</li>
            <li>VITE_FIREBASE_APP_ID</li>
          </ul>
        </div>
        <RouterView />
      </main>

      <footer class="statusbar">
        <span class="statusbar__zone">● ZONE: ARCHIVE</span>
        <span class="statusbar__mid">PHOTOTOOLS v0.1.0</span>
        <span class="statusbar__right">USER: {{ who }} // {{ clock }}</span>
      </footer>
    </div>
  </div>
</template>

<style scoped>
.shell {
  min-height: 100dvh;
  display: grid;
  /* The status bar is the last row rather than fixed: a fixed bar overlaps the
     final control on a short phone viewport, which check:layout would pass and
     a thumb would not. */
  grid-template-rows: auto auto 1fr;
  /* `minmax(0, 1fr)`, not the implicit `auto`. An `auto` column grows to the widest
     row's minimum width, and the status bar's is one unbreakable line of Orbitron —
     a proportional face, so it even changes width as the clock ticks. It sat 13–18px
     under 390 on one machine and 5–11px over on CI, and a signed-in name only a few
     letters long pushed it over everywhere, scrolling the whole application sideways.
     With a zero minimum the column is the screen, and the status bar's own ellipsis
     (`.statusbar__right`) does the work it was written for. */
  grid-template-columns: minmax(0, 1fr);
}

.desktop-sidebar {
  display: none;
}

.main {
  display: grid;
  grid-template-rows: 1fr auto;
  min-width: 0;
}

/* --- top bar (§5.1) ------------------------------------------------------ */

.topbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: var(--space-3);
  padding: 0 var(--space-4);
  min-height: var(--nav-h);
  border-bottom: var(--border-hair);
  background: var(--bg-elevated);
}

.brand {
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  text-decoration: none;
}
.brand__text {
  display: inline-flex;
  align-items: baseline;
  gap: var(--space-2);
}
.brand__name {
  font-family: var(--font-ui);
  font-weight: 500;
  font-size: 14px;
  letter-spacing: 0.08em;
  color: var(--text-heading);
}
.brand__sub {
  font-family: var(--font-label);
  font-size: 12px;
  letter-spacing: 0.1em;
  color: var(--text-disabled);
}

.session {
  display: flex;
  align-items: center;
  gap: var(--space-2);
}
.session__who {
  font-family: var(--font-body);
  font-size: 12px;
  color: var(--text-muted);
  /* An address is long and the bar is 48px; truncate rather than wrap it. */
  max-width: 16ch;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.session--sidebar {
  flex-direction: column;
  align-items: flex-start;
}
.session--sidebar .session__who {
  max-width: 100%;
}

/* --- tabs (§5.1): terminal mode selectors -------------------------------- */

.tabs-wrap {
  position: relative;
  border-bottom: var(--border-hair);
  background: var(--bg-elevated);
}
.tabs-wrap::before,
.tabs-wrap::after {
  content: '';
  position: absolute;
  top: 0;
  bottom: 0;
  width: 24px;
  pointer-events: none;
  opacity: 0;
  transition: opacity var(--dur-fast) var(--ease);
}
.tabs-wrap::before {
  left: 0;
  background: linear-gradient(to right, var(--bg-elevated), transparent);
}
.tabs-wrap::after {
  right: 0;
  background: linear-gradient(to left, var(--bg-elevated), transparent);
}
.tabs-wrap.has-left::before {
  opacity: 1;
}
.tabs-wrap.has-right::after {
  opacity: 1;
}

.tabs {
  display: flex;
  gap: var(--space-4);
  /* On a 390px phone the labels do not fit, and wrapping them pushes content
     below the fold. A scroller keeps the terminal row intact (§7). */
  overflow-x: auto;
  padding: 0 var(--space-4);
  scrollbar-width: none;
}
.tabs::-webkit-scrollbar {
  display: none;
}

.tab {
  flex: 0 0 auto;
  display: inline-flex;
  align-items: center;
  min-height: 44px;
  padding: 0 var(--space-1);
  font-family: var(--font-label);
  font-size: 13px;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  text-decoration: none;
  white-space: nowrap;
  color: var(--text-muted);
  border-bottom: 2px solid transparent;
  transition: color var(--dur-fast) var(--ease);
}
.tab:hover {
  color: var(--text);
}

/* The step number, not the label: dimmer than whatever it precedes, including
   the active tab's accent, so the eye lands on the word first. */
.tab__step {
  margin-right: 0.5ch;
  color: var(--text-disabled);
  text-shadow: none;
}
.tab.router-link-exact-active {
  color: var(--accent);
  border-bottom-color: var(--accent);
  text-shadow: var(--glow-phosphor);
}

.content {
  padding: var(--space-5) var(--space-4) var(--space-7);
}

.notice {
  display: grid;
  gap: var(--space-2);
  border: 1px solid var(--accent-warm);
  border-radius: var(--radius-md);
  color: var(--text);
  padding: var(--space-3);
  margin-bottom: var(--space-5);
  font-size: 13px;
}
.notice__title {
  font-family: var(--font-label);
  letter-spacing: 0.1em;
  color: var(--accent-warm);
  text-shadow: var(--glow-amber);
}
.notice__vars {
  list-style: none;
  display: grid;
  gap: var(--space-1);
  font-family: var(--font-body);
  color: var(--accent-warm);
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
  /* One line, always. Wrapping doubles the bar's height and the layout below
     it was measured against 28px. */
  white-space: nowrap;
}
.statusbar__zone {
  font-family: var(--font-label);
  font-size: 13px;
  color: var(--accent-warm);
}
.statusbar__right {
  font-family: var(--font-label);
  font-size: 13px;
  overflow: hidden;
  text-overflow: ellipsis;
}
/* Tracking is what overflows first on a narrow phone; the values matter more
   than the letter-spacing does. */
@media (max-width: 420px) {
  .statusbar {
    letter-spacing: 0.04em;
    font-size: 11px;
    gap: var(--space-2);
  }
}
/* The centre label is the first thing to go on a phone (§5.8 mobile). */
.statusbar__mid {
  display: none;
}
@media (min-width: 768px) {
  .statusbar__mid {
    display: inline;
  }
}

@media (min-width: 1024px) {
  .shell {
    grid-template-columns: 232px minmax(0, 1fr);
    grid-template-rows: 1fr;
    min-height: 100vh;
  }
  .desktop-sidebar {
    display: flex;
  }
  .topbar,
  .tabs-wrap {
    display: none;
  }
  .main {
    min-height: 100vh;
  }
  .content {
    padding: var(--space-5) var(--space-6) var(--space-7);
  }
}
</style>

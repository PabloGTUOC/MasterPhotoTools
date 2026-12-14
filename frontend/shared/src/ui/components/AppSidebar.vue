<script setup lang="ts">
export interface SidebarLink {
  to: string;
  label: string;
  step: string;
}

defineProps<{
  brand: string;
  sub: string;
  links: SidebarLink[];
}>();
</script>

<template>
  <aside class="sidebar">
    <div class="brand">
      <span class="brand__name">{{ brand }}</span>
      <span class="brand__sub">{{ sub }}</span>
    </div>

    <nav aria-label="Tools">
      <RouterLink v-for="link in links" :key="link.to" :to="link.to" class="nav-item">
        <span class="nav-item__step">{{ link.step }}</span>{{ link.label }}
      </RouterLink>
    </nav>

    <div class="spacer"></div>

    <div v-if="$slots.footer" class="sidebar__footer">
      <slot name="footer" />
    </div>
  </aside>
</template>

<style scoped>
/* --- sidebar (§6.4): the roll list pattern, applied to tools ------------- */

.sidebar {
  display: flex;
  flex-direction: column;
  gap: var(--space-1);
  padding: var(--space-4) var(--space-3);
  border-right: var(--border-hair);
  background: var(--bg-elevated);
}

.brand {
  display: grid;
  gap: 2px;
  padding: var(--space-2) var(--space-2) var(--space-5);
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

nav {
  display: grid;
  gap: 1px;
}

.nav-item {
  padding: var(--space-2) var(--space-3);
  text-decoration: none;
  font-family: var(--font-label);
  font-size: 13px;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  color: var(--text-muted);
  /* The active marker is a left border, so the label never moves as it
     activates — a shifting nav is the fastest way to feel cheap. */
  border-left: 2px solid transparent;
  transition: color var(--dur-fast) var(--ease);
}
.nav-item:hover {
  color: var(--text);
  background: var(--bg-panel);
}

/* Fixed width so the labels line up in a column rather than stepping in and
   out by a character. Dimmer than the label, including on the active item:
   the number is an index, the word is the thing. */
.nav-item__step {
  display: inline-block;
  width: 3ch;
  color: var(--text-disabled);
  text-shadow: none;
}
.nav-item.router-link-exact-active {
  color: var(--accent);
  border-left-color: var(--accent);
  background: var(--bg-panel);
  text-shadow: var(--glow-phosphor);
}

.spacer {
  flex: 1;
}

.sidebar__footer {
  padding: var(--space-3) var(--space-2) var(--space-1);
  border-top: var(--border-hair);
}
</style>

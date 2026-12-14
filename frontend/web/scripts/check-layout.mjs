/**
 * Phase 6 acceptance: layout verified at 390 px width.
 *
 * Serves the production build and drives a real browser at an iPhone-class
 * viewport, asserting that no route scrolls sideways and that every interactive
 * control is a comfortable touch target. Screenshots land in `layout-proof/` for
 * a human to look at.
 */
import { createServer } from 'node:http';
import { readFileSync, existsSync, mkdirSync, readdirSync, statSync } from 'node:fs';
import { extname, join, normalize } from 'node:path';
import { chromium } from 'playwright';

/**
 * The environment pre-installs a Chromium build that may not match the version
 * this Playwright pins, and downloading another is not on. Point at whichever
 * pre-installed binary is present, and fall back to Playwright's own lookup.
 */
function preinstalledChromium() {
  const root = process.env.PLAYWRIGHT_BROWSERS_PATH ?? '/opt/pw-browsers';
  if (!existsSync(root)) return undefined;
  for (const dir of readdirSync(root)) {
    for (const rel of ['chrome-linux/chrome', 'chrome-linux/headless_shell']) {
      const candidate = join(root, dir, rel);
      if (existsSync(candidate)) return candidate;
    }
  }
  return undefined;
}

const WIDTH = 390;
const HEIGHT = 844;
const DIST = 'dist';
const OUT = 'layout-proof';

const TYPES = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.json': 'application/json',
};

// Workflow order, so the screenshots in `layout-proof/` read the way the
// navigation bar does.
const ROUTES = [
  '/', '/dates', '/rename', '/timeline', '/geotag', '/tiff-to-jpeg',
  '/split', '/border', '/contact-sheet', '/transform',
];

if (!existsSync(DIST) || !existsSync(join(DIST, 'index.html'))) {
  console.error(`No ${DIST}/ — run \`npm run build\` first.`);
  process.exit(1);
}

function newestMtime(dir) {
  let latest = 0;
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, entry.name);
    if (entry.isDirectory()) {
      latest = Math.max(latest, newestMtime(p));
    } else if (entry.isFile()) {
      latest = Math.max(latest, statSync(p).mtimeMs);
    }
  }
  return latest;
}

const distMtime = statSync(join(DIST, 'index.html')).mtimeMs;
const srcMtime = Math.max(newestMtime('src'), newestMtime('../shared/src'));
if (srcMtime > distMtime) {
  console.error('dist/ is older than the sources — run `npm run build` first.');
  process.exit(1);
}
mkdirSync(OUT, { recursive: true });

// A single-page app: unknown paths fall back to index.html.
const server = createServer((req, res) => {
  const url = (req.url ?? '/').split('?')[0];
  const candidate = join(DIST, normalize(url));
  const file = existsSync(candidate) && extname(candidate) ? candidate : join(DIST, 'index.html');
  res.writeHead(200, { 'Content-Type': TYPES[extname(file)] ?? 'application/octet-stream' });
  res.end(readFileSync(file));
});

await new Promise((resolve) => server.listen(0, resolve));
const base = `http://127.0.0.1:${server.address().port}`;

const browser = await chromium.launch({ executablePath: preinstalledChromium() });
const page = await browser.newPage({
  viewport: { width: WIDTH, height: HEIGHT },
  deviceScaleFactor: 2,
  isMobile: true,
  hasTouch: true,
});

const failures = [];

for (const route of ROUTES) {
  await page.goto(`${base}${route}`, { waitUntil: 'networkidle' });
  await page.waitForTimeout(150);

  const report = await page.evaluate((width) => {
    /**
     * True if an ancestor scrolls horizontally by design, or clips.
     *
     * `auto`/`scroll` is a deliberate strip — the tab bar, a wide table.
     * `hidden` is a map: Leaflet lays a grid of 256px tiles across a pane far
     * wider than the element that clips it, and those tiles can no more scroll
     * the page than a strip's contents can. What is being asserted is that the
     * **page** does not scroll sideways, and `documentWidth` below asserts it
     * outright; this walk exists to name the element responsible when it does.
     */
    const insideScroller = (el) => {
      for (let node = el; node && node !== document.body; node = node.parentElement) {
        const overflow = getComputedStyle(node).overflowX;
        if (overflow === 'auto' || overflow === 'scroll' || overflow === 'hidden') return true;
      }
      return false;
    };

    const overflowing = [];
    for (const el of document.querySelectorAll('body *')) {
      const rect = el.getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) continue;
      // Content inside a deliberately scrollable strip is not page overflow;
      // the assertion that the *page* does not scroll sideways still stands.
      if (insideScroller(el)) continue;
      if (rect.right > width + 1) {
        overflowing.push(`${el.tagName.toLowerCase()}.${el.className || '(no class)'}`);
      }
    }

    const small = [];
    for (const el of document.querySelectorAll('button, a, input, select, textarea')) {
      const rect = el.getBoundingClientRect();
      if (rect.width === 0 && rect.height === 0) continue;

      // A checkbox or radio is a small glyph; what the finger lands on is its
      // label, so that is what must be big enough.
      const isTick = el.tagName === 'INPUT' && (el.type === 'checkbox' || el.type === 'radio');
      const target = isTick ? (el.closest('label') ?? el) : el;
      const height = target.getBoundingClientRect().height;

      if (height < 40) {
        small.push(`${el.tagName.toLowerCase()}${isTick ? `[${el.type}]` : ''} ${height.toFixed(0)}px`);
      }
    }

    return {
      documentWidth: document.documentElement.scrollWidth,
      overflowing: overflowing.slice(0, 5),
      small: small.slice(0, 5),
      chrome: (() => {
        function parseRgb(str) {
          const m = str.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
          return m ? [Number(m[1]), Number(m[2]), Number(m[3])] : null;
        }
        function relLum([r, g, b]) {
          const lin = [r, g, b].map((v) => {
            const s = v / 255;
            return s <= 0.03928 ? s / 12.92 : Math.pow((s + 0.055) / 1.055, 2.4);
          });
          return 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
        }
        const bar = document.querySelector('.tabs-wrap');
        const inactive = document.querySelector('.tabs .tab:not(.router-link-exact-active)');
        let tabContrast = null;
        if (bar && inactive) {
          const bg = parseRgb(getComputedStyle(bar).backgroundColor);
          const fg = parseRgb(getComputedStyle(inactive).color);
          if (bg && fg) {
            const l1 = Math.max(relLum(bg), relLum(fg));
            const l2 = Math.min(relLum(bg), relLum(fg));
            tabContrast = (l1 + 0.05) / (l2 + 0.05);
          }
        }
        const topbar = document.querySelector('.topbar');
        const brandText = document.querySelector('.brand__text');
        let brandOffset = null;
        if (topbar && brandText) {
          const tr = topbar.getBoundingClientRect();
          const br = brandText.getBoundingClientRect();
          brandOffset = Math.abs((br.top + br.height / 2) - (tr.top + tr.height / 2));
        }
        return {
          tabContrast,
          brandOffset,
          hasLeft: bar?.classList.contains('has-left') ?? false,
          hasRight: bar?.classList.contains('has-right') ?? false,
        };
      })(),
    };
  }, WIDTH);

  const name = route === '/' ? 'home' : route.slice(1);
  await page.screenshot({ path: join(OUT, `${name}.png`), fullPage: true });

  if (report.documentWidth > WIDTH) {
    failures.push(`${route}: page scrolls sideways (${report.documentWidth}px > ${WIDTH}px)`);
  }
  if (report.overflowing.length) {
    failures.push(`${route}: element past the viewport — ${report.overflowing.join(', ')}`);
  }
  if (report.small.length) {
    failures.push(`${route}: touch target under 40px — ${report.small.join(', ')}`);
  }
  if (report.chrome.tabContrast === null || report.chrome.tabContrast < 4.5) {
    failures.push(`${route}: inactive tab contrast is ${report.chrome.tabContrast?.toFixed(2)}, expected >= 4.5`);
  }
  if (report.chrome.brandOffset === null || report.chrome.brandOffset > 2) {
    failures.push(`${route}: brand text vertical offset is ${report.chrome.brandOffset?.toFixed(2)}px, expected <= 2px`);
  }
  if (route === '/' && !report.chrome.hasRight) {
    failures.push(`${route}: at 390px tab bar should show right fade (has-right)`);
  }

  console.log(
    `${route.padEnd(16)} width=${report.documentWidth}px ` +
      `contrast=${report.chrome.tabContrast?.toFixed(1)} ` +
      `${report.overflowing.length === 0 && report.small.length === 0 ? 'ok' : 'PROBLEM'}`,
  );
}

// UI-14: run every route at 1440×900 as well
const LAPTOP_W = 1440;
const LAPTOP_H = 900;
await page.setViewportSize({ width: LAPTOP_W, height: LAPTOP_H });
let laptopAssertions = 0;

for (const route of ROUTES) {
  await page.goto(`${base}${route}`, { waitUntil: 'networkidle' });
  await page.waitForTimeout(150);

  const laptop = await page.evaluate((w) => {
    const bar = document.querySelector('.tabs-wrap');
    const topbar = document.querySelector('.topbar');
    const sidebar = document.querySelector('aside.sidebar');
    const navItems = Array.from(document.querySelectorAll('aside.sidebar .nav-item'));
    const activeItems = navItems.filter((el) => el.classList.contains('router-link-exact-active'));
    const activeItem = activeItems[0] ?? null;
    const footerSession = document.querySelector('aside.sidebar .sidebar__footer .session');
    const nav = document.querySelector('aside.sidebar nav');

    const results = document.querySelector('.tool__results');
    const form = document.querySelector('.tool > form, .tool > div');
    const previewBtn = Array.from(document.querySelectorAll('.actions button')).find((b) =>
      b.textContent?.includes('Preview changes'),
    );
    const rr = results?.getBoundingClientRect();
    const fr = form?.getBoundingClientRect();
    const pr = previewBtn?.getBoundingClientRect();
    const sr = sidebar?.getBoundingClientRect();
    const fsr = footerSession?.getBoundingClientRect();
    const nr = nav?.getBoundingClientRect();

    return {
      docWidth: document.documentElement.scrollWidth,
      docHeight: document.documentElement.scrollHeight,
      hasLeft: bar?.classList.contains('has-left') ?? false,
      hasRight: bar?.classList.contains('has-right') ?? false,
      topbarDisplay: topbar ? getComputedStyle(topbar).display : null,
      tabsDisplay: bar ? getComputedStyle(bar).display : null,
      sidebarLeft: sr?.left ?? null,
      sidebarWidth: sr?.width ?? 0,
      steps: navItems.map((el) => el.querySelector('.nav-item__step')?.textContent?.trim() ?? ''),
      firstLabel: navItems[0]?.textContent?.replace(/^\d+/, '').trim() ?? '',
      activeCount: activeItems.length,
      activeHref: activeItem?.getAttribute('href') ?? null,
      activeBorderLeft: activeItem ? getComputedStyle(activeItem).borderLeftColor : null,
      footerVisible: Boolean(fsr && fsr.height > 0 && nr && fsr.top > nr.bottom),
      footerText: footerSession?.textContent?.trim() ?? '',
      hasResults: Boolean(results),
      resultsRightOfForm: rr && fr ? rr.left >= fr.right - 1 : false,
      resultsLeft: rr?.left ?? null,
      formRight: fr?.right ?? null,
      previewBtnBottom: pr?.bottom ?? null,
      previewBtnTop: pr?.top ?? null,
    };
  }, LAPTOP_W);

  laptopAssertions++;
  if (laptop.docWidth > LAPTOP_W) {
    failures.push(`${route} at 1440px: horizontal scroll (${laptop.docWidth}px > ${LAPTOP_W}px)`);
  }
  laptopAssertions++;
  if (laptop.hasLeft || laptop.hasRight) {
    failures.push(`${route} at 1440px: tab bar should have no fade`);
  }
  laptopAssertions++;
  const expectedSteps = ['01', '02', '03', '04', '05', '06', '07', '08', '09', '10'];
  if (
    laptop.sidebarLeft !== 0 ||
    laptop.sidebarWidth <= 0 ||
    laptop.firstLabel !== 'Home' ||
    laptop.steps.join(',') !== expectedSteps.join(',')
  ) {
    failures.push(
      `${route} at 1440px: sidebar links mismatch (first=${laptop.firstLabel}, steps=${laptop.steps.join(',')})`,
    );
  }
  laptopAssertions++;
  if (
    laptop.activeCount !== 1 ||
    laptop.activeHref !== route ||
    !laptop.activeBorderLeft ||
    laptop.activeBorderLeft === 'rgba(0, 0, 0, 0)'
  ) {
    failures.push(
      `${route} at 1440px: active route not highlighted (count=${laptop.activeCount}, href=${laptop.activeHref})`,
    );
  }
  laptopAssertions++;
  if (!laptop.footerVisible || !laptop.footerText) {
    failures.push(`${route} at 1440px: session missing at bottom of sidebar`);
  }
  laptopAssertions++;
  if (laptop.topbarDisplay !== 'none' || laptop.tabsDisplay !== 'none') {
    failures.push(
      `${route} at 1440px: topbar (${laptop.topbarDisplay}) and tabs (${laptop.tabsDisplay}) must be display:none`,
    );
  }

  if (route !== '/') {
    laptopAssertions++;
    if (!laptop.hasResults || !laptop.resultsRightOfForm) {
      failures.push(
        `${route} at 1440px: .tool__results (left=${laptop.resultsLeft}) not right of form (right=${laptop.formRight})`,
      );
    }
  }

  if (route === '/geotag') {
    laptopAssertions++;
    if (
      laptop.previewBtnTop === null ||
      laptop.previewBtnTop < 0 ||
      laptop.previewBtnBottom > LAPTOP_H
    ) {
      failures.push(
        `/geotag at 1440px: Preview changes button (${laptop.previewBtnTop}..${laptop.previewBtnBottom}) outside 900px viewport`,
      );
    }
    console.log(`  /geotag at 1440x900: scrollHeight=${laptop.docHeight}px, Preview changes bottom=${Math.round(laptop.previewBtnBottom)}px`);

    // Keyboard test on FieldHint "Why?" disclosure
    const firstSummary = page.locator('.field-hint__summary').first();
    await firstSummary.focus();
    await page.keyboard.press('Enter');
    await page.waitForTimeout(50);
    const isOpen = await page.locator('.field-hint__details').first().evaluate((el) => el.open);
    laptopAssertions++;
    if (!isOpen) {
      failures.push('/geotag at 1440px: FieldHint "Why?" did not open on Enter key');
    }
    // Close it again before screenshot
    await page.keyboard.press('Enter');
    await page.waitForTimeout(50);
  }

  const name = route === '/' ? 'home' : route.slice(1);
  await page.screenshot({ path: join(OUT, `${name}-1440.png`), fullPage: true });

  if (route === '/geotag' || route === '/timeline' || route === '/rename') {
    const previewBtn = page.locator('.actions button', { hasText: 'Preview changes' });
    await previewBtn.click();
    await page.waitForTimeout(250);
    await page.screenshot({ path: join(OUT, `${name}-1440-after.png`), fullPage: true });
  }
}
console.log(`Laptop (1440x900): ${ROUTES.length} routes checked, ${laptopAssertions} assertions (was 31).`);

// UI-18: run every route at 1024×768 (the sidebar breakpoint)
const TABLET_W = 1024;
const TABLET_H = 768;
await page.setViewportSize({ width: TABLET_W, height: TABLET_H });
let tabletAssertions = 0;

for (const route of ROUTES) {
  await page.goto(`${base}${route}`, { waitUntil: 'networkidle' });
  await page.waitForTimeout(150);

  const tablet = await page.evaluate(() => {
    const bar = document.querySelector('.tabs-wrap');
    const topbar = document.querySelector('.topbar');
    const sidebar = document.querySelector('aside.sidebar');
    const navItems = Array.from(document.querySelectorAll('aside.sidebar .nav-item'));
    const activeItems = navItems.filter((el) => el.classList.contains('router-link-exact-active'));
    const activeItem = activeItems[0] ?? null;
    const footerSession = document.querySelector('aside.sidebar .sidebar__footer .session');
    const nav = document.querySelector('aside.sidebar nav');
    const sr = sidebar?.getBoundingClientRect();
    const fsr = footerSession?.getBoundingClientRect();
    const nr = nav?.getBoundingClientRect();

    return {
      docWidth: document.documentElement.scrollWidth,
      topbarDisplay: topbar ? getComputedStyle(topbar).display : null,
      tabsDisplay: bar ? getComputedStyle(bar).display : null,
      sidebarLeft: sr?.left ?? null,
      sidebarWidth: sr?.width ?? 0,
      steps: navItems.map((el) => el.querySelector('.nav-item__step')?.textContent?.trim() ?? ''),
      firstLabel: navItems[0]?.textContent?.replace(/^\d+/, '').trim() ?? '',
      activeCount: activeItems.length,
      activeHref: activeItem?.getAttribute('href') ?? null,
      activeBorderLeft: activeItem ? getComputedStyle(activeItem).borderLeftColor : null,
      footerVisible: Boolean(fsr && fsr.height > 0 && nr && fsr.top > nr.bottom),
      footerText: footerSession?.textContent?.trim() ?? '',
    };
  });

  tabletAssertions++;
  if (tablet.docWidth > TABLET_W) {
    failures.push(`${route} at 1024px: horizontal scroll (${tablet.docWidth}px > ${TABLET_W}px)`);
  }
  tabletAssertions++;
  const expectedSteps = ['01', '02', '03', '04', '05', '06', '07', '08', '09', '10'];
  if (
    tablet.sidebarLeft !== 0 ||
    tablet.sidebarWidth <= 0 ||
    tablet.firstLabel !== 'Home' ||
    tablet.steps.join(',') !== expectedSteps.join(',')
  ) {
    failures.push(
      `${route} at 1024px: sidebar links mismatch (first=${tablet.firstLabel}, steps=${tablet.steps.join(',')})`,
    );
  }
  tabletAssertions++;
  if (
    tablet.activeCount !== 1 ||
    tablet.activeHref !== route ||
    !tablet.activeBorderLeft ||
    tablet.activeBorderLeft === 'rgba(0, 0, 0, 0)'
  ) {
    failures.push(
      `${route} at 1024px: active route not highlighted (count=${tablet.activeCount}, href=${tablet.activeHref})`,
    );
  }
  tabletAssertions++;
  if (!tablet.footerVisible || !tablet.footerText) {
    failures.push(`${route} at 1024px: session missing at bottom of sidebar`);
  }
  tabletAssertions++;
  if (tablet.topbarDisplay !== 'none' || tablet.tabsDisplay !== 'none') {
    failures.push(
      `${route} at 1024px: topbar (${tablet.topbarDisplay}) and tabs (${tablet.tabsDisplay}) must be display:none`,
    );
  }

  const name = route === '/' ? 'home' : route.slice(1);
  await page.screenshot({ path: join(OUT, `${name}-1024.png`), fullPage: true });
}
console.log(`Breakpoint (1024x768): ${ROUTES.length} routes checked, ${tabletAssertions} assertions.`);

await browser.close();
server.close();

if (failures.length) {
  console.error(`\nLayout problems at ${WIDTH}px:`);
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}
console.log(`\nAll ${ROUTES.length} routes clean at ${WIDTH}x${HEIGHT}. Screenshots in ${OUT}/`);

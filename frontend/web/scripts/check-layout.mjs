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

// Also verify at 1440×900 on Home and Geotag: no tab bar fade, and save screenshots for UI-13
await page.setViewportSize({ width: 1440, height: 900 });
for (const [route, shot] of [['/', 'home-1440.png'], ['/geotag', 'geotag-1440.png']]) {
  await page.goto(`${base}${route}`, { waitUntil: 'networkidle' });
  await page.waitForTimeout(150);
  const fades = await page.evaluate(() => {
    const bar = document.querySelector('.tabs-wrap');
    return {
      hasLeft: bar?.classList.contains('has-left') ?? false,
      hasRight: bar?.classList.contains('has-right') ?? false,
    };
  });
  if (fades.hasLeft || fades.hasRight) {
    failures.push(`${route} at 1440px: tab bar should have no fade (got ${JSON.stringify(fades)})`);
  }
  await page.screenshot({ path: join(OUT, shot), fullPage: true });
}

await browser.close();
server.close();

if (failures.length) {
  console.error(`\nLayout problems at ${WIDTH}px:`);
  for (const failure of failures) console.error(`  - ${failure}`);
  process.exit(1);
}
console.log(`\nAll ${ROUTES.length} routes clean at ${WIDTH}x${HEIGHT}. Screenshots in ${OUT}/`);

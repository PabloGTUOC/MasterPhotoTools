/**
 * UI-1 acceptance script: verify Rollchrome application shell and rail.
 *
 * Checks (at 1024×700, 1280×800 and 1920×1080):
 * 1. Develop: load folder, select photo, scroll content to bottom.
 *    Assert: no page scroll (scrollHeight <= innerHeight + 1), no horizontal scroll,
 *    sidebar top === 0 and height === innerHeight (±1), all 3 nav links fully inside viewport.
 * 2. Edit: load photo, expand all collapsible sections in adjustment panel,
 *    scroll content and panel to bottom. Assert same 4 invariants.
 * 3. Batch: scroll content to bottom. Assert same 4 invariants.
 * 4. Rail: sidebar is 56 ± 1 px wide, each nav link is at least 56 px tall,
 *    aria-labels match Develop, Edit, Batch, and clicking each navigates to #/, #/edit, #/batch.
 *
 * Screenshots written to layout-proof/shell-<screen>-<width>.png.
 */

import { existsSync, mkdirSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, URL } from 'node:url';
import { createServer } from 'vite';
import vue from '@vitejs/plugin-vue';
import { chromium } from 'playwright';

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

const OUT = fileURLToPath(new URL('../layout-proof', import.meta.url));
mkdirSync(OUT, { recursive: true });

const ui = fileURLToPath(new URL('../../shared/src/ui', import.meta.url));
const harness = fileURLToPath(new URL('./app-harness', import.meta.url));
const stubApi = fileURLToPath(new URL('./app-harness/stub-api.ts', import.meta.url));
const hostSrc = fileURLToPath(new URL('../src', import.meta.url));

console.log('Starting Vite server for application shell harness...');
const server = await createServer({
  root: harness,
  configFile: false,
  plugins: [vue()],
  resolve: {
    dedupe: ['vue', 'vue-router'],
    alias: [
      { find: /^@ui\//, replacement: `${ui}/` },
      { find: /^@host\/api$/, replacement: stubApi },
      { find: /^@host\//, replacement: `${hostSrc}/` },
    ],
  },
  server: {
    fs: {
      allow: [
        harness,
        ui,
        fileURLToPath(new URL('..', import.meta.url)),
        fileURLToPath(new URL('../..', import.meta.url)),
      ],
    },
  },
  logLevel: 'warn',
});
await server.listen();

const bound = server.httpServer.address();
const host = bound.family === 'IPv6' ? `[${bound.address}]` : bound.address;
const base = `http://${host}:${bound.port}`;

console.log(`Harness server listening at ${base}`);

const browser = await chromium.launch({
  executablePath: preinstalledChromium(),
  headless: true,
});

const page = await browser.newPage({
  viewport: { width: 1024, height: 700 },
  deviceScaleFactor: 2,
});
page.setDefaultTimeout(15000);

const failures = [];
let passedAssertions = 0;

function assert(condition, message) {
  if (condition) {
    passedAssertions++;
  } else {
    failures.push(message);
    console.error(`  FAIL: ${message}`);
  }
}

const SIZES = [
  { width: 1024, height: 700 },
  { width: 1280, height: 800 },
  { width: 1920, height: 1080 },
];

const watchdog = setTimeout(() => {
  console.error('\ncheck:shell FAILED: watchdog timeout after 8 minutes');
  process.exit(1);
}, 8 * 60 * 1000);
watchdog.unref();

try {
  for (const size of SIZES) {
    console.log(`\nTesting window size ${size.width}×${size.height}...`);
    await page.setViewportSize({ width: size.width, height: size.height });

    // --- Helper for the 4 shell assertions ---
    async function assertShellInvariants(screenName) {
      const metrics = await page.evaluate(() => ({
        scrollHeight: document.documentElement.scrollHeight,
        clientHeight: document.documentElement.clientHeight,
        innerHeight: window.innerHeight,
        scrollWidth: document.documentElement.scrollWidth,
        clientWidth: document.documentElement.clientWidth,
        innerWidth: window.innerWidth,
        scrollX: window.scrollX || document.documentElement.scrollLeft || 0,
        scrollY: window.scrollY || document.documentElement.scrollTop || 0,
      }));

      // 1. Page itself does not scroll vertically
      assert(
        metrics.scrollHeight <= metrics.innerHeight + 1,
        `[${screenName} ${size.width}×${size.height}] Page scrollHeight (${metrics.scrollHeight}) exceeds innerHeight + 1 (${metrics.innerHeight + 1})`
      );

      // 2. No horizontal page scroll
      assert(
        metrics.scrollWidth <= metrics.innerWidth + 1 && metrics.scrollX === 0,
        `[${screenName} ${size.width}×${size.height}] Horizontal page scroll detected: scrollWidth=${metrics.scrollWidth}, innerWidth=${metrics.innerWidth}, scrollX=${metrics.scrollX}`
      );

      // 3. .topbar bounding box has top === 0 and width === innerWidth (±1)
      const topbarBox = await page.locator('.topbar').boundingBox();
      if (!topbarBox) {
        assert(false, `[${screenName} ${size.width}×${size.height}] .topbar element not found or invisible`);
      } else {
        assert(
          Math.abs(topbarBox.y) <= 1,
          `[${screenName} ${size.width}×${size.height}] .topbar top is ${topbarBox.y}, expected 0 (±1)`
        );
        assert(
          Math.abs(topbarBox.width - size.width) <= 1,
          `[${screenName} ${size.width}×${size.height}] .topbar width is ${topbarBox.width}, expected ${size.width} (±1)`
        );
      }

      // 4. All three screen switch buttons lie fully inside the viewport
      const navButtons = page.locator('nav [role="radiogroup"] button[role="radio"]');
      const navCount = await navButtons.count();
      assert(
        navCount === 3,
        `[${screenName} ${size.width}×${size.height}] Expected 3 screen switch buttons, found ${navCount}`
      );
      for (let i = 0; i < navCount; i++) {
        const btnBox = await navButtons.nth(i).boundingBox();
        if (!btnBox) {
          assert(false, `[${screenName} ${size.width}×${size.height}] Screen button #${i} has no bounding box`);
          continue;
        }
        const inside =
          btnBox.y >= 0 &&
          btnBox.y + btnBox.height <= size.height &&
          btnBox.x >= 0 &&
          btnBox.x + btnBox.width <= size.width;
        assert(
          inside,
          `[${screenName} ${size.width}×${size.height}] Screen button #${i} (${btnBox.x}, ${btnBox.y}, ${btnBox.width}×${btnBox.height}) not fully inside viewport (${size.width}×${size.height})`
        );
      }
    }

    // =========================================================================
    // 1. Develop
    // =========================================================================
    console.log(`  1. Develop screen at ${size.width}×${size.height}...`);
    await page.goto(`${base}/#/`, { waitUntil: 'networkidle' });
    const devFolderInput = page.locator('input[placeholder="/path/to/raw/photos"]');
    await devFolderInput.fill('/Volumes/Photos/RAW');
    await devFolderInput.press('Enter');

    await page.waitForSelector('.thumbnail-card', { timeout: 10000 });
    await page.locator('.thumbnail-card').first().click();
    await page.waitForTimeout(200);

    // Scroll .content to bottom
    await page.evaluate(() => {
      const content = document.querySelector('.content');
      if (content) content.scrollTop = content.scrollHeight;
    });
    await page.waitForTimeout(100);

    await assertShellInvariants('Develop');

    // UI-16: folder row collapsed, chip in #topbar-context right of switch, switch centred, topbar height preserved
    const devTopbar = await page.evaluate(() => {
      const topbar = document.querySelector('header.topbar')?.getBoundingClientRect();
      const nav = document.querySelector('.topbar__nav')?.getBoundingClientRect();
      const chip = document.querySelector('#topbar-context .topbar-folder-chip')?.getBoundingClientRect();
      const rowCount = document.querySelectorAll('header.top-bar').length;
      if (!topbar || !nav || !chip) return null;
      return {
        topbarHeight: topbar.height,
        navCenter: nav.left + nav.width / 2,
        navRight: nav.right,
        chipLeft: chip.left,
        chipRight: chip.right,
        rowCount,
      };
    });
    assert(
      devTopbar !== null &&
        devTopbar.rowCount === 0 &&
        Math.abs(devTopbar.topbarHeight - 48) <= 1 &&
        devTopbar.chipLeft >= devTopbar.navRight - 1 &&
        devTopbar.chipRight <= size.width + 1 &&
        Math.abs(devTopbar.navCenter - size.width / 2) <= 2,
      `[Develop ${size.width}×${size.height}] Topbar context check failed: ${JSON.stringify(devTopbar)}`,
    );

    // Filmstrip lies fully inside viewport (UI-7)
    const filmstripLoc = page.locator('[role="listbox"][aria-label="Photographs"]');
    const filmstripBox = await filmstripLoc.boundingBox();
    assert(
      filmstripBox !== null &&
        filmstripBox.x >= -1 &&
        filmstripBox.y >= -1 &&
        filmstripBox.x + filmstripBox.width <= size.width + 1 &&
        filmstripBox.y + filmstripBox.height <= size.height + 1,
      `[Develop ${size.width}×${size.height}] Filmstrip (${JSON.stringify(filmstripBox)}) not fully inside viewport (${size.width}×${size.height})`,
    );

    // run-button lies inside viewport (UI-7)
    const runBtnLoc = page.locator('[data-testid="run-button"]');
    const runBtnBox = await runBtnLoc.boundingBox();
    assert(
      runBtnBox !== null &&
        runBtnBox.x >= -1 &&
        runBtnBox.y >= -1 &&
        runBtnBox.x + runBtnBox.width <= size.width + 1 &&
        runBtnBox.y + runBtnBox.height <= size.height + 1,
      `[Develop ${size.width}×${size.height}] run-button (${JSON.stringify(runBtnBox)}) not fully inside viewport (${size.width}×${size.height})`,
    );

    await page.screenshot({ path: join(OUT, `shell-develop-${size.width}.png`) });

    // =========================================================================
    // 2. Edit
    // =========================================================================
    console.log(`  2. Edit screen at ${size.width}×${size.height}...`);
    await page.goto(`${base}/#/edit`, { waitUntil: 'networkidle' });
    const editPathInput = page.locator('input[placeholder="/path/to/image.jpg"]');
    await editPathInput.fill('/Volumes/Photos/sample.jpg');
    await editPathInput.press('Enter');

    await page.waitForSelector('canvas[data-testid="edit-canvas"]', { timeout: 10000 });
    await page.waitForTimeout(200);

    // Expand every collapsible section inside the adjustments panel (do NOT click Choose…)
    while (true) {
      const collapsibles = page.locator('.adjustment-panel button.collapsible-section__toggle[aria-expanded="false"]');
      const count = await collapsibles.count();
      let clickedOne = false;
      for (let i = 0; i < count; i++) {
        const btn = collapsibles.nth(i);
        if (!(await btn.isVisible())) continue;
        const text = (await btn.textContent()) || '';
        if (text.includes('Choose')) continue;
        await btn.click();
        await page.waitForTimeout(50);
        clickedOne = true;
        break;
      }
      if (!clickedOne) break;
    }

    // Scroll .content and the panel's own scroll container to bottom
    await page.evaluate(() => {
      const content = document.querySelector('.content');
      if (content) content.scrollTop = content.scrollHeight;
      const panel = document.querySelector('.adjustment-panel');
      if (panel) panel.scrollTop = panel.scrollHeight;
    });
    await page.waitForTimeout(100);

    await assertShellInvariants('Edit');

    // UI-16: folder row collapsed, chip in #topbar-context right of switch, switch centred, topbar height preserved
    const editTopbar = await page.evaluate(() => {
      const topbar = document.querySelector('header.topbar')?.getBoundingClientRect();
      const nav = document.querySelector('.topbar__nav')?.getBoundingClientRect();
      const chip = document.querySelector('#topbar-context .topbar-folder-chip')?.getBoundingClientRect();
      const inputCount = document.querySelectorAll('input[placeholder="/path/to/image.jpg"]').length;
      if (!topbar || !nav || !chip) return null;
      return {
        topbarHeight: topbar.height,
        navCenter: nav.left + nav.width / 2,
        navRight: nav.right,
        chipLeft: chip.left,
        chipRight: chip.right,
        inputCount,
      };
    });
    assert(
      editTopbar !== null &&
        editTopbar.inputCount === 0 &&
        Math.abs(editTopbar.topbarHeight - 48) <= 1 &&
        editTopbar.chipLeft >= editTopbar.navRight - 1 &&
        editTopbar.chipRight <= size.width + 1 &&
        Math.abs(editTopbar.navCenter - size.width / 2) <= 2,
      `[Edit ${size.width}×${size.height}] Topbar context check failed: ${JSON.stringify(editTopbar)}`,
    );
    await page.screenshot({ path: join(OUT, `shell-edit-${size.width}.png`) });

    // =========================================================================
    // 3. Batch
    // =========================================================================
    console.log(`  3. Batch screen at ${size.width}×${size.height}...`);
    await page.goto(`${base}/#/batch`, { waitUntil: 'networkidle' });
    await page.waitForSelector('.bulk-lut-page', { timeout: 10000 });
    await page.waitForTimeout(200);

    // Scroll .content to bottom
    await page.evaluate(() => {
      const content = document.querySelector('.content');
      if (content) content.scrollTop = content.scrollHeight;
    });
    await page.waitForTimeout(100);

    await assertShellInvariants('Batch');
    await page.screenshot({ path: join(OUT, `shell-batch-${size.width}.png`) });

    // =========================================================================
    // 4. The screen switch (SegmentedControl, QL-3a)
    // =========================================================================
    console.log(`  4. The screen switch at ${size.width}×${size.height}...`);
    const topbarHeaderBox = await page.locator('.topbar').boundingBox();
    if (!topbarHeaderBox) {
      assert(false, `[Nav ${size.width}×${size.height}] .topbar element not found`);
    } else {
      assert(
        topbarHeaderBox.height >= 40,
        `[Nav ${size.width}×${size.height}] .topbar height is ${topbarHeaderBox.height}px, expected >= 40px`
      );
    }

    const switchButtons = page.locator('nav [role="radiogroup"] button[role="radio"]');
    const expectedLabels = ['Develop', 'Edit', 'Batch'];
    const expectedHashes = ['#/', '#/edit', '#/batch'];

    for (let i = 0; i < 3; i++) {
      const btn = switchButtons.nth(i);
      const box = await btn.boundingBox();
      if (!box) {
        assert(false, `[Nav ${size.width}×${size.height}] Screen button #${i} has no bounding box`);
      } else {
        assert(
          box.height >= 31.5,
          `[Nav ${size.width}×${size.height}] Screen button #${i} (${expectedLabels[i]}) height is ${box.height}px, expected >= 32px`
        );
      }
      const label = ((await btn.textContent()) ?? '').trim();
      assert(
        label === expectedLabels[i],
        `[Nav ${size.width}×${size.height}] Screen button #${i} label is "${label}", expected "${expectedLabels[i]}"`
      );
    }

    // Check WCAG contrast of inactive screen button against the segmented well background
    const contrast = await page.evaluate(() => {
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
      const well = document.querySelector('nav [role="radiogroup"]');
      const inactive = document.querySelector('nav [role="radiogroup"] button[role="radio"][aria-checked="false"]');
      if (!well || !inactive) return null;
      const bg = parseRgb(getComputedStyle(well).backgroundColor);
      const fg = parseRgb(getComputedStyle(inactive).color);
      if (!bg || !fg) return null;
      const l1 = Math.max(relLum(bg), relLum(fg));
      const l2 = Math.min(relLum(bg), relLum(fg));
      return (l1 + 0.05) / (l2 + 0.05);
    });
    assert(
      contrast !== null && contrast >= 4.5,
      `[Nav ${size.width}×${size.height}] Inactive screen switch contrast is ${contrast?.toFixed(2)}, expected >= 4.5`
    );

    // Test navigation by clicking each option and verifying aria-checked follows
    for (let i = 0; i < 3; i++) {
      const btn = switchButtons.nth(i);
      await btn.click();
      await page.waitForTimeout(100);
      const currentHash = await page.evaluate(() => window.location.hash);
      assert(
        currentHash === expectedHashes[i],
        `[Nav ${size.width}×${size.height}] Clicking screen button #${i} gave hash "${currentHash}", expected "${expectedHashes[i]}"`
      );
      for (let j = 0; j < 3; j++) {
        const checked = await switchButtons.nth(j).getAttribute('aria-checked');
        const expected = j === i ? 'true' : 'false';
        assert(
          checked === expected,
          `[Nav ${size.width}×${size.height}] After clicking #${i}, button #${j} aria-checked is "${checked}", expected "${expected}"`
        );
      }
    }

    // Test Tab reaches the screen switch and Arrow keys move selection + route
    await switchButtons.nth(0).click();
    await page.waitForTimeout(100);
    await page.locator('.brand').click();
    let reachedSwitch = false;
    for (let step = 0; step < 5; step++) {
      await page.keyboard.press('Tab');
      const inSwitch = await page.evaluate(() => {
        const active = document.activeElement;
        return Boolean(active && active.closest('nav [role="radiogroup"]'));
      });
      if (inSwitch) {
        reachedSwitch = true;
        break;
      }
    }
    assert(
      reachedSwitch,
      `[Nav ${size.width}×${size.height}] Tab did not reach the screen switch`
    );

    await page.keyboard.press('ArrowRight');
    await page.waitForTimeout(100);
    assert(
      (await page.evaluate(() => window.location.hash)) === '#/edit' &&
        (await switchButtons.nth(1).getAttribute('aria-checked')) === 'true',
      `[Nav ${size.width}×${size.height}] ArrowRight from Develop did not move to Edit`
    );

    await page.keyboard.press('ArrowLeft');
    await page.waitForTimeout(100);
    assert(
      (await page.evaluate(() => window.location.hash)) === '#/' &&
        (await switchButtons.nth(0).getAttribute('aria-checked')) === 'true',
      `[Nav ${size.width}×${size.height}] ArrowLeft from Edit did not return to Develop`
    );

    if (size.width === 1280) {
      // UI-17: Edit's active tab survives a trip to Develop and back; also capture Develop's Light tab at 1280x800
      await switchButtons.nth(1).click();
      await page.waitForTimeout(100);
      await page.locator('#edit-tab-colour').click();
      await page.waitForTimeout(50);
      await switchButtons.nth(0).click();
      await page.waitForTimeout(100);
      await page.locator('#develop-tab-light').click();
      await page.waitForTimeout(100);
      const ui17Dir = join(OUT, 'ui17');
      mkdirSync(ui17Dir, { recursive: true });
      await page.screenshot({ path: join(ui17Dir, 'develop-light-1280.png') });
      await switchButtons.nth(1).click();
      await page.waitForTimeout(100);
      assert(
        (await page.locator('#edit-tab-colour').getAttribute('aria-selected')) === 'true',
        '[UI-17] Edit active tab (Colour) survives a trip to Develop and back'
      );
    }
  }
} catch (err) {
  failures.push(`Unexpected error: ${err.message}\n${err.stack}`);
} finally {
  await browser.close();
  await server.close();
}

console.log(`\n${passedAssertions} assertions passed.`);

if (failures.length > 0) {
  console.error(`\ncheck:shell FAILED with ${failures.length} failure(s):`);
  for (const f of failures) {
    console.error(`- ${f}`);
  }
  process.exit(1);
} else {
  console.log('\ncheck:shell PASSED cleanly.');
}

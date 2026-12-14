/**
 * UI-2 acceptance script: verify Edit's layout, resizable adjustments panel,
 * collapsible histogram, popover pickers, toolbar single-row reflow, and spin arrow removal.
 *
 * Checks at 1024×700, 1280×800 and 1920×1080 at panel widths 320 and 560:
 * - (a) .content's scrollHeight <= clientHeight + 1.
 * - (b) No control is clipped in .adjustment-panel.
 * - (c) Export render button and save-status lie inside viewport at scroll top and bottom.
 * - (d) Canvas viewport overlay buttons on a single row (same top ±2px) when canvas >= 560px.
 * - (e) Every input[type="number"] has computed appearance textfield.
 * - (f) Dragging edit-divider clamps to 320 and 560, remembered across reload.
 * - (g) Path field Choose... opens overlay without moving canvas top (±1), Escape closes it.
 * - (h) Histogram toggle hides plot, state survives reload.
 *
 * Screenshots written to layout-proof/edit-layout-<width>-<min|max>.png.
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

console.log('Starting Vite server for application shell harness (check:edit-layout)...');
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
  console.error('\ncheck:edit-layout FAILED: watchdog timeout after 8 minutes');
  process.exit(1);
}, 8 * 60 * 1000);
watchdog.unref();

async function setPanelWidthViaDrag(targetWidth) {
  const divider = page.locator('[data-testid="edit-divider"]');
  const box = await divider.boundingBox();
  if (!box) throw new Error('Divider bounding box not found');
  const currentWidth = await page.evaluate(() => {
    return document.querySelector('.adjustment-panel')?.getBoundingClientRect().width ?? 380;
  });
  // Panel is on right. Moving divider left expands panel, moving right narrows panel.
  // delta = currentWidth - targetWidth (if delta > 0, panel must shrink -> move divider right by delta; if delta < 0, panel must grow -> move divider left)
  const moveX = (currentWidth - targetWidth);
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + moveX, box.y + box.height / 2);
  await page.mouse.up();
  await page.waitForTimeout(100);
}

try {
  // Clear any existing localStorage keys first
  await page.goto(`${base}/#/edit`, { waitUntil: 'networkidle' });
  await page.evaluate(() => {
    localStorage.removeItem('rollchrome.edit.panelWidth');
    localStorage.removeItem('rollchrome.edit.histogramVisible');
  });

  for (const size of SIZES) {
    console.log(`\nTesting window size ${size.width}×${size.height}...`);
    await page.setViewportSize({ width: size.width, height: size.height });

    // 1. Open #/edit and load /Volumes/Photos/sample.jpg as check-shell.mjs does
    await page.goto(`${base}/#/edit`, { waitUntil: 'networkidle' });
    const changeBtn = page.locator('[data-testid="folder-change"]');
    if (await changeBtn.isVisible()) {
      await changeBtn.click();
    }
    const editPathInput = page.locator('input[placeholder="/path/to/image.jpg"]');
    await editPathInput.fill('/Volumes/Photos/sample.jpg');
    await editPathInput.press('Enter');

    await page.waitForSelector('canvas[data-testid="edit-canvas"]', { timeout: 10000 });
    await page.waitForTimeout(200);

    // 2. Expand every section: click .adjustment-panel .collapsible-section__toggle[aria-expanded="false"] until none left
    while (true) {
      const collapsibles = page.locator('.adjustment-panel .collapsible-section__toggle[aria-expanded="false"]:visible');
      const count = await collapsibles.count();
      if (count === 0) break;
      await collapsibles.first().click();
      await page.waitForTimeout(50);
    }

    // 3. Do the checks with the panel at its minimum (320), then at its maximum (560)
    for (const targetWidth of [320, 560]) {
      const mode = targetWidth === 320 ? 'min' : 'max';
      console.log(`  Checking panel at ${mode} (${targetWidth}px)...`);

      // Set width by dragging edit-divider
      await setPanelWidthViaDrag(targetWidth);

      const panelBox = await page.locator('.adjustment-panel').boundingBox();
      assert(
        panelBox && Math.abs(panelBox.width - targetWidth) <= 1.5,
        `[${size.width}×${size.height} ${mode}] Panel width is ${panelBox?.width}px, expected ${targetWidth} (±1.5)`
      );

      // (a) .content's scrollHeight <= clientHeight + 1
      const contentMetrics = await page.evaluate(() => {
        const content = document.querySelector('.content');
        if (!content) return null;
        return {
          scrollHeight: content.scrollHeight,
          clientHeight: content.clientHeight,
        };
      });
      assert(
        contentMetrics && contentMetrics.scrollHeight <= contentMetrics.clientHeight + 1,
        `[${size.width}×${size.height} ${mode}] .content scrollHeight (${contentMetrics?.scrollHeight}) exceeds clientHeight + 1 (${(contentMetrics?.clientHeight ?? 0) + 1})`
      );

      // (b) No control is clipped in .adjustment-panel
      const clippedControls = await page.evaluate(() => {
        const offenders = [];
        const panel = document.querySelector('.adjustment-panel');
        if (!panel) return [{ tag: 'none', className: 'none', text: 'no .adjustment-panel' }];

        const elements = panel.querySelectorAll('button, input, select, textarea, label, canvas, svg');
        for (const el of elements) {
          const rect = el.getBoundingClientRect();
          if (rect.width <= 0 || rect.height <= 0) continue;

          // Find nearest ancestor whose overflow or overflowX is auto, scroll, hidden, clip
          let ancestor = el.parentElement;
          let clipAncestor = null;
          while (ancestor) {
            const style = window.getComputedStyle(ancestor);
            const ov = style.overflow;
            const ovX = style.overflowX;
            if (['auto', 'scroll', 'hidden', 'clip'].includes(ov) || ['auto', 'scroll', 'hidden', 'clip'].includes(ovX)) {
              clipAncestor = ancestor;
              break;
            }
            ancestor = ancestor.parentElement;
          }

          if (clipAncestor) {
            const aRect = clipAncestor.getBoundingClientRect();
            const leftOver = rect.left < aRect.left - 1.5;
            const rightOver = rect.right > aRect.right + 1.5;
            if (leftOver || rightOver) {
              offenders.push({
                tag: el.tagName.toLowerCase(),
                className: el.className,
                text: (el.textContent || '').trim().slice(0, 30),
                rect: { left: Math.round(rect.left), right: Math.round(rect.right), width: Math.round(rect.width) },
                ancestorRect: { left: Math.round(aRect.left), right: Math.round(aRect.right), width: Math.round(aRect.width) },
                offense: leftOver ? 'left-clipped' : 'right-clipped',
              });
            }
          }
        }
        return offenders;
      });

      if (clippedControls.length > 0) {
        for (const off of clippedControls) {
          console.error(`  Offender: <${off.tag} class="${off.className}"> "${off.text}" - ${off.offense} (rect.right=${off.rect.right}, ancestor.right=${off.ancestorRect.right})`);
        }
      }
      assert(
        clippedControls.length === 0,
        `[${size.width}×${size.height} ${mode}] Found ${clippedControls.length} clipped controls in .adjustment-panel`
      );

      // (c) With panel body scrolled to top and then bottom, Export render button and save-status lie inside viewport
      for (const scrollPos of ['top', 'bottom']) {
        await page.evaluate((pos) => {
          const panel = document.querySelector('.adjustment-panel');
          if (panel) {
            panel.scrollTop = pos === 'top' ? 0 : panel.scrollHeight;
          }
        }, scrollPos);
        await page.waitForTimeout(50);

        const footerMetrics = await page.evaluate(() => {
          const exportBtn = document.querySelector('[data-testid="export-btn"]');
          const saveStatus = document.querySelector('[data-testid="save-status"]');
          if (!exportBtn || !saveStatus) return { found: false };

          const eRect = exportBtn.getBoundingClientRect();
          const sRect = saveStatus.getBoundingClientRect();
          const vHeight = window.innerHeight;
          const vWidth = window.innerWidth;

          const eInside = eRect.top >= 0 && eRect.bottom <= vHeight && eRect.left >= 0 && eRect.right <= vWidth;
          const sInside = sRect.top >= 0 && sRect.bottom <= vHeight && sRect.left >= 0 && sRect.right <= vWidth;

          return {
            found: true,
            exportInside: eInside,
            saveStatusInside: sInside,
            eRect: { top: Math.round(eRect.top), bottom: Math.round(eRect.bottom) },
            sRect: { top: Math.round(sRect.top), bottom: Math.round(sRect.bottom) },
            vHeight,
          };
        });

        assert(
          footerMetrics.found && footerMetrics.exportInside && footerMetrics.saveStatusInside,
          `[${size.width}×${size.height} ${mode} scroll=${scrollPos}] Export render button or save-status outside viewport: ${JSON.stringify(footerMetrics)}`
        );
      }

      // (d) At canvas widths >= 560 px, all of .canvas-viewport__overlay's buttons have the same top, ±2 px
      const overlayMetrics = await page.evaluate(() => {
        const canvasEl = document.querySelector('.canvas-viewport');
        if (!canvasEl) return null;
        const canvasWidth = canvasEl.getBoundingClientRect().width;
        const buttons = [...document.querySelectorAll('.canvas-viewport__overlay button')];
        const tops = buttons.map((b) => b.getBoundingClientRect().top);
        return {
          canvasWidth,
          buttonCount: buttons.length,
          tops,
          diff: tops.length > 0 ? Math.max(...tops) - Math.min(...tops) : 0,
        };
      });

      if (overlayMetrics && overlayMetrics.canvasWidth >= 560) {
        assert(
          overlayMetrics.diff <= 2,
          `[${size.width}×${size.height} ${mode}] Canvas width ${overlayMetrics.canvasWidth}px >= 560px, but overlay buttons tops diff is ${overlayMetrics.diff}px (expected <= 2px)`
        );
      }

      // (e) Every input[type="number"] has computed appearance equal to textfield
      const numberInputsAppearance = await page.evaluate(() => {
        const inputs = [...document.querySelectorAll('input[type="number"]')];
        return inputs.map((inp) => ({
          testId: inp.getAttribute('data-testid') || '',
          appearance: window.getComputedStyle(inp).appearance,
        }));
      });
      const nonTextfield = numberInputsAppearance.filter((i) => i.appearance !== 'textfield');
      assert(
        nonTextfield.length === 0,
        `[${size.width}×${size.height} ${mode}] Number inputs with appearance != textfield: ${JSON.stringify(nonTextfield)}`
      );

      // Screenshot to layout-proof/edit-layout-<width>-<min|max>.png
      const screenshotPath = join(OUT, `edit-layout-${size.width}-${mode}.png`);
      await page.screenshot({ path: screenshotPath });
    }
  }

  // =========================================================================
  // Detailed Functional Assertions: (f), (g), (h)
  // =========================================================================
  console.log('\nAsserting divider clamping and memory (f)...');
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto(`${base}/#/edit`, { waitUntil: 'networkidle' });
  const changeBtnF = page.locator('[data-testid="folder-change"]');
  if (await changeBtnF.isVisible()) {
    await changeBtnF.click();
  }
  const pathInpF = page.locator('input[placeholder="/path/to/image.jpg"]');
  await pathInpF.fill('/Volumes/Photos/sample.jpg');
  await pathInpF.press('Enter');
  await page.waitForSelector('canvas[data-testid="edit-canvas"]', { timeout: 10000 });
  await page.waitForTimeout(200);

  // Drag divider by +2000 px (mouse moves right -> panel clamps to 320)
  const divEl = page.locator('[data-testid="edit-divider"]');
  let divBox = await divEl.boundingBox();
  assert(!!divBox, 'Divider bounding box found');
  if (divBox) {
    await page.mouse.move(divBox.x + divBox.width / 2, divBox.y + divBox.height / 2);
    await page.mouse.down();
    await page.mouse.move(divBox.x + divBox.width / 2 + 2000, divBox.y + divBox.height / 2);
    await page.mouse.up();
    await page.waitForTimeout(100);

    const w320 = await page.evaluate(() => document.querySelector('.adjustment-panel')?.getBoundingClientRect().width);
    assert(Math.abs((w320 || 0) - 320) <= 1, `Dragging edit-divider by +2000 clamps panel to 320 (±1), got ${w320}`);

    // Drag divider by -2000 px (mouse moves left -> panel clamps to 560)
    divBox = await divEl.boundingBox();
    if (divBox) {
      await page.mouse.move(divBox.x + divBox.width / 2, divBox.y + divBox.height / 2);
      await page.mouse.down();
      await page.mouse.move(divBox.x + divBox.width / 2 - 2000, divBox.y + divBox.height / 2);
      await page.mouse.up();
      await page.waitForTimeout(100);

      const w560 = await page.evaluate(() => document.querySelector('.adjustment-panel')?.getBoundingClientRect().width);
      assert(Math.abs((w560 || 0) - 560) <= 1, `Dragging edit-divider by -2000 clamps panel to 560 (±1), got ${w560}`);

      // Reload and reopen photograph, verify last width is kept
      await page.reload({ waitUntil: 'networkidle' });
      const reloadInp = page.locator('input[placeholder="/path/to/image.jpg"]');
      await reloadInp.fill('/Volumes/Photos/sample.jpg');
      await reloadInp.press('Enter');
      await page.waitForSelector('canvas[data-testid="edit-canvas"]', { timeout: 10000 });
      await page.waitForTimeout(100);

      const wReload = await page.evaluate(() => document.querySelector('.adjustment-panel')?.getBoundingClientRect().width);
      assert(Math.abs((wReload || 0) - 560) <= 1, `After reload and reopening photo, panel width 560 is kept, got ${wReload}`);

      // Clear key at the end
      await page.evaluate(() => localStorage.removeItem('rollchrome.edit.panelWidth'));
    }
  }

  // (g) Path field Choose... overlay assertion
  console.log('Asserting PathField overlay popover (g)...');
  await page.locator('[data-testid="folder-change"]').click();
  await page.waitForTimeout(50);
  const canvasTopBefore = await page.evaluate(() => {
    return document.querySelector('canvas[data-testid="edit-canvas"]')?.getBoundingClientRect().top ?? 0;
  });

  const chooseBtn = page.locator('[data-testid="path-browse"]').first();
  await chooseBtn.click();
  await page.waitForTimeout(100);

  const canvasTopAfter = await page.evaluate(() => {
    return document.querySelector('canvas[data-testid="edit-canvas"]')?.getBoundingClientRect().top ?? 0;
  });

  assert(
    Math.abs(canvasTopAfter - canvasTopBefore) <= 1,
    `Clicking Choose... moved canvas top: before=${canvasTopBefore}, after=${canvasTopAfter}`
  );

  const pickerEl = page.locator('.picker');
  assert(await pickerEl.isVisible(), 'FolderPicker should be visible after clicking Choose...');

  await page.keyboard.press('Escape');
  await page.waitForTimeout(100);
  assert(!(await pickerEl.isVisible()), 'FolderPicker should be closed after pressing Escape');
  await page.locator('[data-testid="folder-done"]').click();
  await page.waitForTimeout(50);

  // (h) Histogram toggle hides plot and survives reload
  console.log('Asserting Histogram toggle and memory (h)...');
  const histToggle = page.locator('[data-testid="histogram-toggle"]');
  const histPlot = page.locator('.canvas-viewport__histogram [data-testid="histogram-plot"]');

  assert(await histPlot.isVisible(), 'Histogram plot is visible initially');

  await histToggle.click();
  await page.waitForTimeout(100);
  assert(!(await histPlot.isVisible()), 'Histogram plot is hidden after clicking toggle');

  // Reload and reopen photograph
  await page.reload({ waitUntil: 'networkidle' });
  const histInp = page.locator('input[placeholder="/path/to/image.jpg"]');
  await histInp.fill('/Volumes/Photos/sample.jpg');
  await histInp.press('Enter');
  await page.waitForSelector('canvas[data-testid="edit-canvas"]', { timeout: 10000 });
  await page.waitForTimeout(100);

  const histPlotReload = page.locator('.canvas-viewport__histogram [data-testid="histogram-plot"]');
  assert(!(await histPlotReload.isVisible()), 'Histogram plot remains hidden after reload');

  // Clear key at end
  await page.evaluate(() => localStorage.removeItem('rollchrome.edit.histogramVisible'));

  // (i) UI-11: panel opens on Basic's first slider, preset block <= 100px, and "..." menu is an overlay
  console.log('Asserting UI-11 panel opening, preset block height, and preset menu overlay (i)...');
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.reload({ waitUntil: 'networkidle' });
  const ui11Inp = page.locator('input[placeholder="/path/to/image.jpg"]');
  await ui11Inp.fill('/Volumes/Photos/sample.jpg');
  await ui11Inp.press('Enter');
  await page.waitForSelector('canvas[data-testid="edit-canvas"]', { timeout: 10000 });
  await page.waitForTimeout(150);

  // Ensure histogram is open at 1280×800 and panel is scrolled to top
  assert(
    await page.locator('.canvas-viewport__histogram [data-testid="histogram-plot"]').isVisible(),
    '[1280×800] Histogram is open on reload'
  );
  await page.evaluate(() => {
    const panel = document.querySelector('.adjustment-panel');
    if (panel) panel.scrollTop = 0;
  });
  await page.waitForTimeout(50);

  const metrics1280 = await page.evaluate(() => {
    const panel = document.querySelector('.adjustment-panel');
    const presetBar = document.querySelector('[data-testid="preset-bar"]');
    const label = document.querySelector('[data-testid="exposure-label"]');
    const slider = document.querySelector('[data-testid="exposure-slider"]');
    const basicToggle = document.querySelector('.collapsible-section__toggle');
    if (!panel || !presetBar || !label || !slider || !basicToggle) return null;
    const pr = panel.getBoundingClientRect();
    const pbr = presetBar.getBoundingClientRect();
    const lr = label.getBoundingClientRect();
    const sr = slider.getBoundingClientRect();
    return {
      presetHeight: pbr.height,
      labelVisible: lr.top >= pr.top - 1 && lr.bottom <= pr.bottom + 1,
      sliderVisible: sr.top >= pr.top - 1 && sr.bottom <= pr.bottom + 1,
      basicTop: basicToggle.getBoundingClientRect().top,
    };
  });
  assert(
    metrics1280 && metrics1280.presetHeight <= 100,
    `[1280×800] Preset block height is ${metrics1280?.presetHeight}px, expected <= 100px`
  );
  assert(
    metrics1280 && metrics1280.labelVisible && metrics1280.sliderVisible,
    `[1280×800] Basic first slider is fully visible in panel without scrolling: ${JSON.stringify(metrics1280)}`
  );
  await page.screenshot({ path: join(OUT, 'edit-panel-1280.png') });

  // Open "..." menu, verify overlay, no layout shift, Escape closes and returns focus
  await page.locator('[data-testid="preset-menu-btn"]').click();
  await page.waitForTimeout(50);
  const menuEl = page.locator('[data-testid="preset-menu"]');
  assert(await menuEl.isVisible(), '[1280×800] Preset "..." menu is visible after click');
  await page.screenshot({ path: join(OUT, 'edit-preset-menu-1280.png') });

  const basicTopAfter = await page.evaluate(
    () => document.querySelector('.collapsible-section__toggle')?.getBoundingClientRect().top ?? null
  );
  assert(
    basicTopAfter !== null && metrics1280 !== null && Math.abs(basicTopAfter - metrics1280.basicTop) <= 1,
    `[1280×800] Basic header did not move when menu opened (${metrics1280?.basicTop} -> ${basicTopAfter})`
  );

  await page.keyboard.press('Escape');
  await page.waitForTimeout(50);
  assert(!(await menuEl.isVisible()), '[1280×800] Preset "..." menu closed on Escape');
  const focusedTestId = await page.evaluate(
    () => document.activeElement?.getAttribute('data-testid') ?? null
  );
  assert(
    focusedTestId === 'preset-menu-btn',
    `[1280×800] Focus returned to preset-menu-btn on Escape (got ${focusedTestId})`
  );

  // At 1024×700 with histogram collapsed, Basic's first slider is visible without scrolling
  await page.setViewportSize({ width: 1024, height: 700 });
  await page.locator('[data-testid="histogram-toggle"]').click();
  await page.waitForTimeout(50);
  assert(
    !(await page.locator('.canvas-viewport__histogram [data-testid="histogram-plot"]').isVisible()),
    '[1024×700] Histogram is collapsed'
  );
  await page.evaluate(() => {
    const panel = document.querySelector('.adjustment-panel');
    if (panel) panel.scrollTop = 0;
  });
  await page.waitForTimeout(50);

  const metrics1024 = await page.evaluate(() => {
    const panel = document.querySelector('.adjustment-panel');
    const presetBar = document.querySelector('[data-testid="preset-bar"]');
    const label = document.querySelector('[data-testid="exposure-label"]');
    const slider = document.querySelector('[data-testid="exposure-slider"]');
    if (!panel || !presetBar || !label || !slider) return null;
    const pr = panel.getBoundingClientRect();
    const pbr = presetBar.getBoundingClientRect();
    const lr = label.getBoundingClientRect();
    const sr = slider.getBoundingClientRect();
    return {
      presetHeight: pbr.height,
      labelVisible: lr.top >= pr.top - 1 && lr.bottom <= pr.bottom + 1,
      sliderVisible: sr.top >= pr.top - 1 && sr.bottom <= pr.bottom + 1,
    };
  });
  assert(
    metrics1024 && metrics1024.presetHeight <= 100,
    `[1024×700] Preset block height is ${metrics1024?.presetHeight}px, expected <= 100px`
  );
  assert(
    metrics1024 && metrics1024.labelVisible && metrics1024.sliderVisible,
    `[1024×700] Basic first slider is fully visible in panel without scrolling: ${JSON.stringify(metrics1024)}`
  );
  await page.screenshot({ path: join(OUT, 'edit-panel-1024.png') });

  await page.evaluate(() => localStorage.removeItem('rollchrome.edit.histogramVisible'));

  // (j) UI-16: Edit row collapse/Change/Done/Esc & overlay histogram (top-right 280px, H shortcut, Crop hide, pointer passthrough)
  console.log('Asserting UI-16 Edit row and overlay histogram (j)...');
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.reload({ waitUntil: 'networkidle' });
  const ui16Inp = page.locator('input[placeholder="/path/to/image.jpg"]');
  await ui16Inp.fill('/Volumes/Photos/sample.jpg');
  await ui16Inp.press('Enter');
  await page.waitForSelector('canvas[data-testid="edit-canvas"]', { timeout: 10000 });
  await page.waitForTimeout(150);

  // Histogram overlay position, width 280, not in panel
  const histPos = await page.evaluate(() => {
    const hist = document.querySelector('.canvas-viewport__histogram');
    const container = document.querySelector('.canvas-viewport__container');
    const inPanel = document.querySelectorAll('.adjustment-panel [data-testid="histogram"]').length;
    if (!hist || !container) return null;
    const h = hist.getBoundingClientRect();
    const c = container.getBoundingClientRect();
    return {
      width: h.width,
      height: h.height,
      topOffset: h.top - c.top,
      rightOffset: c.right - h.right,
      inPanel,
    };
  });
  assert(
    histPos &&
      histPos.inPanel === 0 &&
      Math.abs(histPos.width - 280) <= 1 &&
      Math.abs(histPos.topOffset - 12) <= 2 &&
      Math.abs(histPos.rightOffset - 12) <= 2,
    `[UI-16] Histogram overlay metrics: ${JSON.stringify(histPos)}`
  );

  // H shortcut toggles histogram; H inside exposure number input does not
  const overlayHist = page.locator('.canvas-viewport__histogram');
  assert(await overlayHist.isVisible(), '[UI-16] Histogram overlay is shown by default');
  await page.keyboard.press('h');
  await page.waitForTimeout(50);
  assert(!(await overlayHist.isVisible()), '[UI-16] H hides histogram overlay');
  await page.keyboard.press('h');
  await page.waitForTimeout(50);
  assert(await overlayHist.isVisible(), '[UI-16] H shows histogram overlay again');

  const expNum = page.locator('input[data-testid="exposure-number"]');
  await expNum.focus();
  await page.keyboard.press('h');
  await page.waitForTimeout(50);
  assert(await overlayHist.isVisible(), '[UI-16] H in exposure number input does not toggle histogram');
  await expNum.blur();

  // Crop mode hides histogram, leaving crop restores it
  await page.getByRole('tab', { name: 'Detail' }).click();
  await page.locator('button[data-testid="section-geometry-toggle"]').click();
  await page.waitForTimeout(50);
  await page.locator('button[data-testid="crop-mode-toggle-btn"]').click();
  await page.waitForTimeout(100);
  assert(!(await overlayHist.isVisible()), '[UI-16] Histogram hides in Crop mode');
  await page.locator('button[data-testid="crop-mode-toggle-btn"]').click();
  await page.waitForTimeout(100);
  assert(await overlayHist.isVisible(), '[UI-16] Histogram returns after leaving Crop mode');

  // Click on canvas next to histogram (outside its 280px box) reaches canvas (eyedropper click)
  const clickTarget = await page.evaluate(() => {
    const hist = document.querySelector('.canvas-viewport__histogram')?.getBoundingClientRect();
    const canvas = document.querySelector('canvas[data-testid="edit-canvas"]')?.getBoundingClientRect();
    if (!hist || !canvas) return null;
    // Pick a point on the canvas to the left of the histogram box
    const x = Math.min(canvas.left + canvas.width * 0.25, hist.left - 30);
    const y = Math.max(canvas.top + 20, hist.top + hist.height * 0.5);
    return { x, y };
  });
  assert(clickTarget !== null, '[UI-16] Found click target on canvas outside histogram box');
  if (clickTarget) {
    await page.keyboard.press('w');
    await page.waitForTimeout(50);
    await page.mouse.click(clickTarget.x, clickTarget.y);
    await page.waitForTimeout(100);
    // Eyedropper exits after picking on canvas; if click didn't reach canvas, eyedropper stays active
    const eyedropperActive = await page.evaluate(() =>
      document.querySelector('canvas[data-testid="edit-canvas"]')?.classList.contains('cursor-crosshair') ?? false
    );
    assert(!eyedropperActive, '[UI-16] Click on canvas next to histogram reached canvas');
  }

  // Change... -> focused & selected -> Done collapses; Change... -> Esc collapses; Change... -> new photo collapses
  await page.locator('[data-testid="folder-change"]').click();
  await page.waitForTimeout(50);
  const focusState = await page.evaluate(() => {
    const inp = document.querySelector('input[placeholder="/path/to/image.jpg"]');
    return {
      focused: document.activeElement === inp,
      selectedLen: inp ? (inp.selectionEnd - inp.selectionStart) : 0,
      valLen: inp ? inp.value.length : 0,
    };
  });
  assert(
    focusState.focused && focusState.selectedLen === focusState.valLen && focusState.valLen > 0,
    `[UI-16] Change... focuses and selects Edit path field: ${JSON.stringify(focusState)}`
  );
  await page.locator('[data-testid="folder-done"]').click();
  await page.waitForTimeout(50);
  assert(
    (await page.locator('input[placeholder="/path/to/image.jpg"]').count()) === 0,
    '[UI-16] Done collapses Edit path row'
  );

  await page.locator('[data-testid="folder-change"]').click();
  await page.waitForTimeout(50);
  await page.keyboard.press('Escape');
  await page.waitForTimeout(50);
  assert(
    (await page.locator('input[placeholder="/path/to/image.jpg"]').count()) === 0,
    '[UI-16] Esc collapses Edit path row'
  );

  await page.locator('[data-testid="folder-change"]').click();
  await page.waitForTimeout(50);
  await page.locator('input[placeholder="/path/to/image.jpg"]').fill('/Volumes/Photos/existing_edits.jpg');
  await page.locator('input[placeholder="/path/to/image.jpg"]').press('Enter');
  await page.waitForTimeout(150);
  assert(
    (await page.locator('input[placeholder="/path/to/image.jpg"]').count()) === 0,
    '[UI-16] Opening another photograph collapses Edit path row'
  );

  await page.evaluate(() => localStorage.removeItem('rollchrome.edit.histogramVisible'));

  // (k) UI-17: 5 tabs, visible Basic slider counts (1024/1280/1920), 32px slider rows,
  //     Export settings popover (open, Esc, outside click, not clipped at 1024, size error),
  //     Reset all from ⋯ menu, and UI-17 screenshots.
  console.log('Asserting UI-17 tabs, slider counts, 32px rows, export popover, and reset-all...');
  const ui17Dir = join(OUT, 'ui17');
  mkdirSync(ui17Dir, { recursive: true });

  await page.getByRole('tab', { name: 'Light', exact: true }).click();
  await page.waitForTimeout(50);

  const countVisibleBasicSliders = async () => {
    return page.evaluate(() => {
      const panel = document.querySelector('#edit-tab-light-panel');
      const sliders = Array.from(document.querySelectorAll('[data-testid="section-basic"] .adjustment-slider'));
      if (!panel) return { total: sliders.length, visible: 0, heights: [] };
      panel.scrollTop = 0;
      const pr = panel.getBoundingClientRect();
      const visible = sliders.filter((el) => {
        const r = el.getBoundingClientRect();
        return r.height > 0 && r.top >= pr.top - 1 && r.bottom <= pr.bottom + 1;
      }).length;
      const heights = sliders.map((el) => Number(el.getBoundingClientRect().height.toFixed(1)));
      return { total: sliders.length, visible, heights };
    });
  };

  const sliderCounts = {};
  for (const vp of [
    { name: '1024x700', width: 1024, height: 700 },
    { name: '1280x800', width: 1280, height: 800 },
    { name: '1920x1080', width: 1920, height: 1080 },
  ]) {
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await page.waitForTimeout(80);
    const res = await countVisibleBasicSliders();
    sliderCounts[vp.name] = res.visible;
    console.log(`  [${vp.name}] Basic sliders visible without scrolling: ${res.visible}/${res.total}`);
    for (const h of res.heights) {
      assert(Math.abs(h - 32) <= 1, `[UI-17 ${vp.name}] Slider row height ${h}px must be 32px (±1)`);
    }
  }
  assert(
    sliderCounts['1280x800'] >= 8,
    `[UI-17 1280x800] Expected >= 8 Basic sliders visible without scrolling, got ${sliderCounts['1280x800']}`
  );

  // Five tabs, aria-selected follows click & ArrowRight, each tab shows its sections and hides others
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.waitForTimeout(80);
  const tabExpectations = [
    { value: 'light', label: 'Light', shown: '[data-testid="section-basic"]', hidden: '[data-testid="section-hsl"]' },
    { value: 'colour', label: 'Colour', shown: '[data-testid="section-hsl"]', hidden: '[data-testid="section-basic"]' },
    { value: 'detail', label: 'Detail', shown: '[data-testid="section-detail"]', hidden: '[data-testid="section-hsl"]' },
    { value: 'masks', label: 'Masks', shown: '[data-testid="section-masks"]', hidden: '[data-testid="section-detail"]' },
    { value: 'history', label: 'History', shown: '[data-testid="section-history"]', hidden: '[data-testid="section-masks"]' },
  ];
  for (const t of tabExpectations) {
    await page.locator(`#edit-tab-${t.value}`).click();
    await page.waitForTimeout(80);
    assert(
      (await page.locator(`#edit-tab-${t.value}`).getAttribute('aria-selected')) === 'true',
      `[UI-17] Tab ${t.label} aria-selected is true`
    );
    assert(await page.locator(t.shown).isVisible(), `[UI-17] Tab ${t.label} shows ${t.shown}`);
    assert(!(await page.locator(t.hidden).isVisible()), `[UI-17] Tab ${t.label} hides ${t.hidden}`);
    await page.screenshot({ path: join(ui17Dir, `edit-${t.value}-1280.png`) });
  }

  // ArrowRight wraps from History -> Light
  await page.locator('#edit-tab-history').focus();
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(50);
  assert(
    (await page.locator('#edit-tab-light').getAttribute('aria-selected')) === 'true',
    '[UI-17] ArrowRight from History moves to Light'
  );
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(50);
  assert(
    (await page.locator('#edit-tab-colour').getAttribute('aria-selected')) === 'true',
    '[UI-17] ArrowRight from Light moves to Colour'
  );
  await page.locator('#edit-tab-light').click();
  await page.waitForTimeout(50);

  // Screenshot with a mask selected at 1280x800
  await page.locator('#edit-tab-masks').click();
  await page.waitForTimeout(50);
  if (!(await page.locator('button[data-testid="add-radial-mask"]').isVisible())) {
    await page.locator('button[data-testid="section-masks-toggle"]').click();
    await page.waitForTimeout(50);
  }
  await page.locator('button[data-testid="add-radial-mask"]').click();
  await page.waitForTimeout(100);
  await page.screenshot({ path: join(ui17Dir, 'edit-mask-selected-1280.png') });
  await page.locator('button[data-testid="mask-done"]').click();
  await page.waitForTimeout(80);
  await page.locator('#edit-tab-light').click();
  await page.waitForTimeout(50);

  // Export menu opens & closes (button, Esc, outside click), not clipped at 1024x700, holds fields, size error under Export
  const exportToggle = page.locator('[data-testid="export-settings-toggle"]');
  const exportPopover = page.locator('[data-testid="export-settings-popover"]');
  await exportToggle.click();
  await page.waitForTimeout(80);
  assert(await exportPopover.isVisible(), '[UI-17] Export popover opens on toggle click');
  const exportSurface = await page.evaluate(() => {
    const el = document.querySelector('[data-testid="export-settings-popover"]');
    if (!el) return null;
    const cs = getComputedStyle(el);
    return {
      bg: cs.backgroundColor,
      backdropFilter: cs.backdropFilter || cs.webkitBackdropFilter || 'none',
    };
  });
  const bgMatch = exportSurface?.bg?.match(/^rgba?\(([^)]+)\)$/);
  const bgAlpha = bgMatch ? (bgMatch[1].split(',').length === 4 ? Number(bgMatch[1].split(',')[3].trim()) : 1) : 0;
  assert(
    exportSurface && bgAlpha === 1 && exportSurface.backdropFilter === 'none',
    `[UI-17] Export popover must have opaque background (alpha=1) and no backdrop-filter, got ${JSON.stringify(exportSurface)}`
  );
  await page.screenshot({ path: join(ui17Dir, 'edit-export-menu-1280.png') });

  // Esc closes
  await page.keyboard.press('Escape');
  await page.waitForTimeout(50);
  assert(!(await exportPopover.isVisible()), '[UI-17] Export popover closes on Esc');

  // Toggle again -> outside click closes
  await exportToggle.click();
  await page.waitForTimeout(80);
  await page.mouse.click(100, 100);
  await page.waitForTimeout(50);
  assert(!(await exportPopover.isVisible()), '[UI-17] Export popover closes on outside click');

  // Not clipped at 1024x700 & size error under Export with menu closed
  await page.setViewportSize({ width: 1024, height: 700 });
  await exportToggle.click();
  await page.waitForTimeout(80);
  const popClipped = await page.evaluate(() => {
    const p = document.querySelector('[data-testid="export-settings-popover"]');
    if (!p) return true;
    const r = p.getBoundingClientRect();
    return r.top < 0 || r.left < 0 || r.bottom > window.innerHeight || r.right > window.innerWidth;
  });
  assert(!popClipped, '[UI-17 1024x700] Export popover is not clipped by viewport');
  await page.locator('[data-testid="export-size-select"]').selectOption('LongEdge');
  await page.locator('[data-testid="export-size-input"]').fill('0');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(50);
  assert(
    !(await exportPopover.isVisible()) && (await page.locator('[data-testid="export-size-error"]').isVisible()),
    '[UI-17] Export size error shows under Export with menu closed'
  );
  // Restore valid size
  await exportToggle.click();
  await page.locator('[data-testid="export-size-select"]').selectOption('Full');
  await exportToggle.click();
  await page.setViewportSize({ width: 1280, height: 800 });

  // Reset all from ⋯ menu resets adjustments
  await page.locator('input[data-testid="exposure-number"]').fill('1.5');
  await page.locator('input[data-testid="exposure-number"]').press('Enter');
  await page.waitForTimeout(80);
  await page.locator('button[data-testid="preset-menu-btn"]').click();
  await page.waitForTimeout(50);
  await page.locator('button[data-testid="reset-all-btn"]').click();
  await page.waitForTimeout(100);
  assert(
    Number(await page.locator('input[data-testid="exposure-number"]').inputValue()) === 0,
    '[UI-17] Reset all from ⋯ menu resets exposure to 0'
  );

} catch (err) {
  failures.push(`Execution error: ${err.message}\n${err.stack}`);
  console.error(err);
} finally {
  clearTimeout(watchdog);
  await browser.close();
  await server.close();
}

console.log(`\n${passedAssertions} assertions passed.`);
if (failures.length > 0) {
  console.error(`\nFAILED with ${failures.length} issues:`);
  for (const f of failures) console.error(`  - ${f}`);
  process.exit(1);
}

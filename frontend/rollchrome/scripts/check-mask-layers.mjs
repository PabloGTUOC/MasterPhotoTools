/**
 * ML-3 / ML-5 Mask layers acceptance & verification in a real headless browser.
 *
 * Asserts all 21 ML-3 acceptance criteria plus 2 ML-5 frame-scale & coverage
 * assertions (23 total), numbered 1..23; every failure names its number.
 */

import { existsSync, mkdirSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, URL } from 'node:url';
import assert from 'node:assert/strict';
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
const harness = fileURLToPath(new URL('./edit-harness', import.meta.url));
const stubApi = fileURLToPath(new URL('./edit-harness/stub-api.ts', import.meta.url));
const hostSrc = fileURLToPath(new URL('../src', import.meta.url));

console.log('Starting Vite harness server for check:mask-layers...');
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
  viewport: { width: 1440, height: 900 },
  deviceScaleFactor: 2,
});
page.setDefaultTimeout(20000);
page.on('pageerror', (err) => console.error('PAGE ERROR:', err.message));

const failures = [];
let assertionsRun = 0;

async function runAssertion(num, label, fn) {
  assertionsRun += 1;
  console.log(`Asserting ${num}: ${label}...`);
  try {
    await fn();
    console.log(`  Assertion ${num} PASSED`);
  } catch (err) {
    failures.push({ assertion: num, message: err instanceof Error ? err.message : String(err) });
    console.error(`  Assertion ${num} FAILED:`, err instanceof Error ? err.message : err);
  }
}

try {
  await page.goto(base, { waitUntil: 'networkidle' });
  const pathInput = page.locator('input[placeholder="/path/to/image.jpg"]');
  await pathInput.waitFor({ state: 'visible' });

  const blurAll = async () => {
    await page.evaluate(() => {
      if (document.activeElement && document.activeElement instanceof HTMLElement) {
        document.activeElement.blur();
      }
      window.getSelection()?.removeAllRanges();
    });
  };

  const openPhoto = async (photoPath) => {
    const changeBtn = page.locator('[data-testid="folder-change"]');
    if (await changeBtn.isVisible()) {
      await changeBtn.click();
    }
    await pathInput.fill(photoPath);
    await pathInput.press('Enter');
    await page.waitForTimeout(250);
    await blurAll();
  };

  const selectTab = async (name) => {
    await page.getByRole('tab', { name, exact: true }).click();
    await page.waitForTimeout(50);
  };

  const ensureSectionOpen = async (tabName, sectionTestId) => {
    await selectTab(tabName);
    const section = page.locator(`[data-testid="${sectionTestId}"]`);
    await section.waitFor({ state: 'visible' });
    const isOpen = await section.evaluate((el) => el.classList.contains('is-open'));
    if (!isOpen) {
      await page.locator(`button[data-testid="${sectionTestId}-toggle"]`).click();
      await page.waitForTimeout(80);
    }
  };

  const setSlider = async (testId, value) => {
    const slider = page.locator(`input[data-testid="${testId}-slider"]`);
    await slider.waitFor({ state: 'visible' });
    await slider.evaluate((el, v) => {
      el.value = String(v);
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
    }, value);
    await page.waitForTimeout(100);
  };

  const lastRenderedRecipe = () =>
    page.evaluate(() => JSON.parse(JSON.stringify(window.__STUB__.renders.at(-1)?.recipe ?? null)));

  const isCurvesIdentity = (c) => {
    if (!c) return true;
    for (const ch of ['luma', 'red', 'green', 'blue']) {
      const pts = c[ch];
      if (!pts || pts.length === 0) continue;
      if (pts.length !== 2) return false;
      if (Math.abs(pts[0].x) > 1e-4 || Math.abs(pts[0].y) > 1e-4 || Math.abs(pts[1].x - 1) > 1e-4 || Math.abs(pts[1].y - 1) > 1e-4) {
        return false;
      }
    }
    return true;
  };

  await page.evaluate(() => {
    window.__STUB__.orientation = 1;
    window.__STUB__.toStoredOverride = null;
    window.__STUB__.renders = [];
    window.__STUB__.lastSavedRecipe = null;
    window.__STUB__.recipesByPath = {};
  });

  await openPhoto('/Volumes/Photos/mask_layers_1.jpg');

  // 1. Target bar reads Global; adding a radial mask keeps the current tab and the bar reads its name.
  await runAssertion(
    1,
    'Target bar reads Global; adding a radial mask keeps the current tab and the bar reads its name',
    async () => {
      const initialTarget = (await page.locator('[data-testid="edit-target"]').textContent())?.trim();
      assert.equal(initialTarget, 'Global', `Expected target bar to read "Global", got "${initialTarget}"`);

      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-radial-mask"]').click();
      await page.waitForTimeout(120);

      assert.equal(
        await page.locator('#edit-tab-masks').getAttribute('aria-selected'),
        'true',
        'Adding a radial mask on Masks tab must keep Masks tab active',
      );
      const targetName = (await page.locator('[data-testid="edit-target-name"]').textContent())?.trim();
      assert.equal(targetName, 'Radial 1', `Expected target bar name "Radial 1", got "${targetName}"`);

      // Also verify selecting the mask via its pin while Light is active keeps Light active.
      await page.locator('button[data-testid="edit-target-global"]').click();
      await selectTab('Light');
      await page.locator('[data-testid^="mask-pin-"]').first().click();
      await page.waitForTimeout(100);
      assert.equal(
        await page.locator('#edit-tab-light').getAttribute('aria-selected'),
        'true',
        'Selecting a mask pin while Light tab is active must keep Light tab active',
      );
      assert.equal(
        (await page.locator('[data-testid="edit-target-name"]').textContent())?.trim(),
        'Radial 1',
        'Target bar must read "Radial 1" after selecting pin',
      );
    },
  );

  // 2. With a mask targeted, Light, Colour and Detail are enabled and their sections visible,
  //    and the panel has adjustment-panel--mask-target.
  await runAssertion(
    2,
    'With a mask targeted, Light, Colour and Detail are enabled, sections visible, panel has accent class',
    async () => {
      for (const tabVal of ['light', 'colour', 'detail', 'masks', 'history']) {
        const tabBtn = page.locator(`#edit-tab-${tabVal}`);
        assert.notEqual(
          await tabBtn.getAttribute('aria-disabled'),
          'true',
          `Tab ${tabVal} must not have aria-disabled="true"`,
        );
        assert.equal(await tabBtn.isDisabled(), false, `Tab ${tabVal} must not be disabled`);
      }

      const hasClass = await page.locator('.adjustment-panel').evaluate((el) =>
        el.classList.contains('adjustment-panel--mask-target'),
      );
      assert.ok(hasClass, '.adjustment-panel must carry adjustment-panel--mask-target');

      await selectTab('Light');
      for (const id of ['section-basic', 'section-presence', 'section-tone-curve']) {
        assert.ok(await page.locator(`[data-testid="${id}"]`).isVisible(), `${id} must be visible on Light tab`);
      }
      await selectTab('Colour');
      for (const id of ['section-hsl', 'section-grading', 'section-look']) {
        assert.ok(await page.locator(`[data-testid="${id}"]`).isVisible(), `${id} must be visible on Colour tab`);
      }
      await selectTab('Detail');
      for (const id of ['section-detail', 'section-geometry', 'section-effects']) {
        assert.ok(await page.locator(`[data-testid="${id}"]`).isVisible(), `${id} must be visible on Detail tab`);
      }
    },
  );

  // 3. Exposure, Brightness and Hue moved on Light tab land in masks[0].adjustments.exposure,
  //    .brightness and masks[0].layer.hue; global values stay 0.
  await runAssertion(
    3,
    'Exposure, Brightness and Hue on Light tab land in mask adjustments/layer; global stays 0',
    async () => {
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', 0.8);
      await setSlider('brightness', 25);
      await setSlider('hue', 30);

      const r = await lastRenderedRecipe();
      assert.equal(r.exposure, 0, 'Global exposure must stay 0');
      assert.equal(r.brightness, 0, 'Global brightness must stay 0');
      assert.equal(r.hue, 0, 'Global hue must stay 0');
      assert.equal(r.masks[0].adjustments.exposure, 0.8, 'Mask exposure must be 0.8');
      assert.equal(r.masks[0].adjustments.brightness, 25, 'Mask brightness must be 25');
      assert.equal(r.masks[0].layer?.hue, 30, 'Mask layer.hue must be 30');
    },
  );

  // 4. A tone-curve point added with the mask targeted lands in masks[0].layer.curves,
  //    and global curves stays absent or identity.
  await runAssertion(
    4,
    'Tone-curve point lands in masks[0].layer.curves; global curves stays absent or identity',
    async () => {
      await ensureSectionOpen('Light', 'section-tone-curve');
      const graph = page.locator('[data-testid="curve-graph"]');
      await graph.scrollIntoViewIfNeeded();
      const box = await graph.boundingBox();
      assert.ok(box, 'Curve graph bounding box must exist');
      await page.mouse.click(box.x + box.width * 0.5, box.y + box.height * 0.3);
      await page.waitForTimeout(150);

      const r = await lastRenderedRecipe();
      assert.ok(isCurvesIdentity(r.curves), `Global curves must stay identity, got ${JSON.stringify(r.curves)}`);
      const maskLuma = r.masks[0].layer?.curves?.luma;
      assert.ok(Array.isArray(maskLuma) && maskLuma.length === 3, `Mask layer.curves.luma must have 3 points, got ${JSON.stringify(maskLuma)}`);
    },
  );

  // 5. An HSL band change, B&W on, and a point colour land in layer.hsl, layer.black_and_white,
  //    and layer.point_colours.
  await runAssertion(
    5,
    'HSL band, point colour, and B&W on land in mask layer',
    async () => {
      await ensureSectionOpen('Colour', 'section-hsl');
      await page.locator('[data-testid="hsl-swatch-blue"]').click();
      await setSlider('hsl-slider-saturation', 40);

      // Pick a point colour for the mask
      await page.evaluate(() => {
        window.__STUB__.colourAtResult = { hue: 210, chroma: 0.14, lightness: 0.55 };
      });
      await page.locator('button[data-testid="point-colour-pick-btn"]').click();
      const canvas = page.locator('canvas[data-testid="edit-canvas"]');
      const cbox = await canvas.boundingBox();
      assert.ok(cbox, 'Canvas box must exist');
      await page.mouse.click(cbox.x + cbox.width * 0.5, cbox.y + cbox.height * 0.5);
      await page.waitForTimeout(150);

      // Enable B&W on the mask
      await page.locator('button[data-testid="bw-toggle-btn"]').click();
      await page.waitForTimeout(150);

      const r = await lastRenderedRecipe();
      assert.equal(r.hsl?.blue?.saturation ?? 0, 0, 'Global HSL blue saturation must stay 0');
      assert.equal(r.black_and_white ?? null, null, 'Global black_and_white must stay null');
      assert.equal(r.point_colours?.length ?? 0, 0, 'Global point_colours must stay empty');

      assert.equal(r.masks[0].layer?.hsl?.blue?.saturation, 40, 'Mask layer.hsl.blue.saturation must be 40');
      assert.ok(r.masks[0].layer?.black_and_white, 'Mask layer.black_and_white must be set');
      assert.equal(r.masks[0].layer?.point_colours?.length, 1, 'Mask layer.point_colours must have 1 point');
      assert.equal(r.masks[0].layer?.point_colours?.[0]?.hue, 210, 'Mask point colour hue must be 210');

      // Toggle B&W back off so later assertions are clean
      await page.locator('button[data-testid="bw-toggle-btn"]').click();
      await page.waitForTimeout(100);
    },
  );

  // 6. A grading wheel change lands in layer.grading.
  await runAssertion(
    6,
    'Grading wheel change lands in layer.grading',
    async () => {
      await ensureSectionOpen('Colour', 'section-grading');
      const wheelSvg = page.locator('[data-testid="grading-wheel-shadows-svg"]');
      await wheelSvg.scrollIntoViewIfNeeded();
      const wbox = await wheelSvg.boundingBox();
      assert.ok(wbox, 'Grading wheel SVG bounding box must exist');
      await page.mouse.move(wbox.x + wbox.width * 0.5, wbox.y + wbox.height * 0.5);
      await page.mouse.down();
      await page.mouse.move(wbox.x + wbox.width * 0.7, wbox.y + wbox.height * 0.5);
      await page.mouse.up();
      await page.waitForTimeout(150);

      const r = await lastRenderedRecipe();
      assert.equal(r.grading?.shadows?.saturation ?? 0, 0, 'Global grading shadows saturation must stay 0');
      assert.ok(
        (r.masks[0].layer?.grading?.shadows?.saturation ?? 0) > 0,
        `Mask layer.grading.shadows.saturation must be > 0, got ${JSON.stringify(r.masks[0].layer?.grading)}`,
      );
    },
  );

  // 7. Choosing a LUT and setting its intensity lands in layer.lut and layer.lut_intensity;
  //    global lut is unchanged.
  await runAssertion(
    7,
    'Choosing a LUT and setting intensity lands in layer.lut and layer.lut_intensity; global lut unchanged',
    async () => {
      await ensureSectionOpen('Colour', 'section-look');
      await page.locator('select[data-testid="lut-select"]').selectOption('sha_provia_123');
      await page.waitForTimeout(120);
      await setSlider('lut-intensity', 65);

      const r = await lastRenderedRecipe();
      assert.equal(r.lut ?? null, null, 'Global lut must remain null');
      assert.equal(r.masks[0].layer?.lut?.name, 'Provia_Standard', 'Mask layer.lut.name must be Provia_Standard');
      assert.equal(r.masks[0].layer?.lut?.sha256, 'sha_provia_123', 'Mask layer.lut.sha256 must match');
      assert.ok(
        Math.abs((r.masks[0].layer?.lut_intensity ?? 0) - 0.65) < 1e-4,
        `Mask layer.lut_intensity must be 0.65, got ${r.masks[0].layer?.lut_intensity}`,
      );
    },
  );

  // 8. Glow and the tone mapper land in layer.looks.
  await runAssertion(
    8,
    'Glow and tone mapper land in layer.looks',
    async () => {
      await ensureSectionOpen('Colour', 'section-look');
      await setSlider('glow-amount', 45);
      await page.locator('button[data-testid="tone-mapper-filmic"]').click();
      await page.waitForTimeout(120);

      const r = await lastRenderedRecipe();
      assert.equal(r.looks ?? null, null, 'Global looks must remain null');
      assert.equal(r.masks[0].layer?.looks?.glow_amount, 45, 'Mask layer.looks.glow_amount must be 45');
      assert.equal(r.masks[0].layer?.looks?.tone_mapper, 'aces', 'Mask layer.looks.tone_mapper must be aces');
    },
  );

  // 9. Clarity, Dehaze, noise luminance, sharpening Amount and Radius land in masks[0].detail
  //    (Amount as sharpen_amount with sharpness 0; Radius as sharpen_radius).
  await runAssertion(
    9,
    'Clarity, Dehaze, noise luminance, sharpening Amount and Radius land in masks[0].detail',
    async () => {
      await ensureSectionOpen('Light', 'section-presence');
      await setSlider('presence-clarity', 30);
      await setSlider('presence-dehaze', 20);

      await ensureSectionOpen('Detail', 'section-detail');
      await setSlider('detail-noise-luminance', 40);
      await setSlider('detail-sharpen-amount', 75);
      await setSlider('detail-sharpen-radius', 1.8);

      const r = await lastRenderedRecipe();
      assert.equal(r.detail?.clarity ?? 0, 0, 'Global clarity must stay 0');
      assert.equal(r.detail?.dehaze ?? 0, 0, 'Global dehaze must stay 0');
      assert.equal(r.detail?.noise_luminance ?? 0, 0, 'Global noise_luminance must stay 0');
      assert.equal(r.detail?.sharpen_amount ?? 0, 0, 'Global sharpen_amount must stay 0');
      assert.equal(r.detail?.sharpen_radius ?? 1.0, 1.0, 'Global sharpen_radius must stay 1.0');

      const md = r.masks[0].detail;
      assert.equal(md?.clarity, 30, 'Mask detail.clarity must be 30');
      assert.equal(md?.dehaze, 20, 'Mask detail.dehaze must be 20');
      assert.equal(md?.noise_luminance, 40, 'Mask detail.noise_luminance must be 40');
      assert.equal(md?.sharpen_amount, 75, 'Mask detail.sharpen_amount must be 75');
      assert.equal(md?.sharpness ?? 0, 0, 'Mask detail.sharpness must be 0');
      assert.equal(md?.sharpen_radius, 1.8, 'Mask detail.sharpen_radius must be 1.8');
    },
  );

  // 10. Vignette amount and grain amount land in layer.vignette and layer.grain.
  await runAssertion(
    10,
    'Vignette amount and grain amount land in layer.vignette and layer.grain',
    async () => {
      await ensureSectionOpen('Detail', 'section-effects');
      await setSlider('vignette-amount', -35);
      await setSlider('grain-amount', 42);

      const r = await lastRenderedRecipe();
      assert.equal(r.vignette ?? null, null, 'Global vignette must remain null');
      assert.equal(r.grain ?? null, null, 'Global grain must remain null');
      assert.equal(r.masks[0].layer?.vignette?.amount, -35, 'Mask layer.vignette.amount must be -35');
      assert.equal(r.masks[0].layer?.grain?.amount, 42, 'Mask layer.grain.amount must be 42');
    },
  );

  // 11. Every slider shows the mask's own value: with global Exposure 1.0 and nothing set on
  //     the mask, the targeted Exposure reads 0.
  await runAssertion(
    11,
    'Sliders show the mask own value (global Exposure 1.0, fresh mask reads 0)',
    async () => {
      await openPhoto('/Volumes/Photos/mask_layers_2.jpg');
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', 1.0);
      assert.equal(parseFloat(await page.locator('input[data-testid="exposure-number"]').inputValue()), 1.0);

      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-radial-mask"]').click();
      await page.waitForTimeout(120);

      await ensureSectionOpen('Light', 'section-basic');
      const maskExp = parseFloat(await page.locator('input[data-testid="exposure-number"]').inputValue());
      assert.equal(maskExp, 0, `Fresh mask exposure must read 0 even with global 1.0, got ${maskExp}`);
    },
  );

  // 12. Switching the target between two masks and Global shows each one's own values.
  await runAssertion(
    12,
    'Switching target between two masks and Global shows each own values',
    async () => {
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', -0.5);

      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-linear-mask"]').click();
      await page.waitForTimeout(120);
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', 2.0);

      // Select Mask 1 (Radial 1) -> -0.5
      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('.mask-row button.mask-row__name').nth(0).click();
      await selectTab('Light');
      assert.equal(parseFloat(await page.locator('input[data-testid="exposure-number"]').inputValue()), -0.5);

      // Select Mask 2 (Linear 1) -> 2.0
      await selectTab('Masks');
      await page.locator('.mask-row button.mask-row__name').nth(1).click();
      await selectTab('Light');
      assert.equal(parseFloat(await page.locator('input[data-testid="exposure-number"]').inputValue()), 2.0);

      // Return to Global -> 1.0
      await page.locator('button[data-testid="edit-target-global"]').click();
      assert.equal(parseFloat(await page.locator('input[data-testid="exposure-number"]').inputValue()), 1.0);
    },
  );

  // 13. Geometry's controls, Auto Tone, preset apply/paste/save and copy are disabled with
  //     title "Global only" while a mask is targeted (and Meta+V leaves recipe unchanged),
  //     and enabled again at Global.
  await runAssertion(
    13,
    'Global-only controls disabled with title "Global only" while mask targeted, Meta+V no-op, re-enabled at Global',
    async () => {
      // Save a preset and copy global settings while at Global so apply & paste would otherwise be enabled
      await openPhoto('/Volumes/Photos/mask_layers_global_only.jpg');
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', 0.4);
      await page.locator('button[data-testid="preset-menu-btn"]').click();
      await page.locator('button[data-testid="preset-save-btn"]').click();
      await page.locator('input[data-testid="preset-name-input"]').fill('Warm Preset');
      await page.locator('button[data-testid="preset-submit-btn"]').click();
      await page.waitForTimeout(100);
      await page.locator('button[data-testid="copy-settings-btn"]').click();
      await page.waitForTimeout(80);
      // Change global exposure so pasting would noticeably change it if allowed
      await setSlider('exposure', 0.0);

      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-radial-mask"]').click();
      await page.waitForTimeout(120);

      // Check PresetBar controls
      for (const tid of ['preset-select', 'copy-settings-btn', 'paste-settings-btn']) {
        const el = page.locator(`[data-testid="${tid}"]`);
        assert.equal(await el.isDisabled(), true, `${tid} must be disabled while mask is targeted`);
        assert.equal(await el.getAttribute('title'), 'Global only', `${tid} title must be "Global only"`);
      }
      // Open preset menu and check Save as preset… is disabled with title "Global only"
      await page.locator('button[data-testid="preset-menu-btn"]').click();
      const savePresetBtn = page.locator('button[data-testid="preset-save-btn"]');
      assert.equal(await savePresetBtn.isDisabled(), true, 'preset-save-btn must be disabled while mask is targeted');
      assert.equal(await savePresetBtn.getAttribute('title'), 'Global only', 'preset-save-btn title must be "Global only"');
      await page.locator('button[data-testid="preset-menu-btn"]').click();

      // Check Auto Tone
      await ensureSectionOpen('Light', 'section-basic');
      const autoBtn = page.locator('button[data-testid="auto-tone-btn"]');
      assert.equal(await autoBtn.isDisabled(), true, 'auto-tone-btn must be disabled while mask is targeted');
      assert.equal(await autoBtn.getAttribute('title'), 'Global only', 'auto-tone-btn title must be "Global only"');

      // Check Geometry controls
      await ensureSectionOpen('Detail', 'section-geometry');
      for (const tid of [
        'crop-mode-toggle-btn',
        'geometry-aspect-select',
        'geometry-straighten-slider',
        'rotate-ccw-btn',
        'rotate-cw-btn',
        'flip-h-btn',
        'flip-v-btn',
      ]) {
        const el = page.locator(`[data-testid="${tid}"]`);
        assert.equal(await el.isDisabled(), true, `${tid} must be disabled while mask is targeted`);
        assert.equal(await el.getAttribute('title'), 'Global only', `${tid} title must be "Global only"`);
      }

      // Meta+V while a mask is targeted must leave the recipe unchanged
      const recipeBeforePaste = await lastRenderedRecipe();
      await blurAll();
      await page.keyboard.press('Meta+v');
      await page.waitForTimeout(150);
      const recipeAfterPaste = await lastRenderedRecipe();
      assert.deepEqual(
        recipeAfterPaste,
        recipeBeforePaste,
        'Meta+V while a mask is targeted must leave the recipe unchanged',
      );

      // Return to Global -> controls are enabled again
      await page.locator('button[data-testid="edit-target-global"]').click();
      await page.waitForTimeout(80);
      for (const tid of ['preset-select', 'copy-settings-btn', 'paste-settings-btn']) {
        assert.equal(await page.locator(`[data-testid="${tid}"]`).isDisabled(), false, `${tid} must be re-enabled at Global`);
      }
      await page.locator('button[data-testid="preset-menu-btn"]').click();
      assert.equal(await page.locator('button[data-testid="preset-save-btn"]').isDisabled(), false, 'preset-save-btn must be re-enabled at Global');
      await page.locator('button[data-testid="preset-menu-btn"]').click();

      await ensureSectionOpen('Light', 'section-basic');
      assert.equal(await page.locator('button[data-testid="auto-tone-btn"]').isDisabled(), false, 'auto-tone-btn must be re-enabled at Global');

      await ensureSectionOpen('Detail', 'section-geometry');
      for (const tid of [
        'crop-mode-toggle-btn',
        'geometry-aspect-select',
        'geometry-straighten-slider',
        'rotate-ccw-btn',
        'rotate-cw-btn',
        'flip-h-btn',
        'flip-v-btn',
      ]) {
        assert.equal(await page.locator(`[data-testid="${tid}"]`).isDisabled(), false, `${tid} must be re-enabled at Global`);
      }
    },
  );

  // 14. White-balance eyedropper with a mask targeted sets mask temp/tint so global + mask = picked.
  await runAssertion(
    14,
    'White-balance eyedropper on mask sets mask temp/tint so global + mask = picked',
    async () => {
      await openPhoto('/Volumes/Photos/mask_layers_wb.jpg');
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('temperature', 10);
      await setSlider('tint', -5);

      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-radial-mask"]').click();
      await page.waitForTimeout(100);

      await page.evaluate(() => {
        window.__STUB__.whiteBalanceResult = { temperature: 30, tint: 15, clamped: false };
      });
      await ensureSectionOpen('Light', 'section-basic');
      await page.locator('button[data-testid="eyedropper-btn"]').click();
      const canvas = page.locator('canvas[data-testid="edit-canvas"]');
      const cbox = await canvas.boundingBox();
      assert.ok(cbox, 'Canvas bounding box must exist');
      await page.mouse.click(cbox.x + cbox.width * 0.5, cbox.y + cbox.height * 0.5);
      await page.waitForTimeout(150);

      const r = await lastRenderedRecipe();
      assert.equal(r.temperature, 10, 'Global temperature must stay 10');
      assert.equal(r.tint, -5, 'Global tint must stay -5');
      assert.equal(r.masks[0].adjustments.temperature, 20, 'Mask temperature must be 30 - 10 = 20');
      assert.equal(r.masks[0].adjustments.tint, 20, 'Mask tint must be 15 - (-5) = 20');
      assert.equal(r.temperature + r.masks[0].adjustments.temperature, 30);
      assert.equal(r.tint + r.masks[0].adjustments.tint, 15);
    },
  );

  // 15. Section reset with a mask targeted resets only that mask's fields of that section.
  await runAssertion(
    15,
    'Section reset on targeted mask resets only that mask fields of that section',
    async () => {
      await openPhoto('/Volumes/Photos/mask_layers_reset.jpg');
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', 1.0);

      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-radial-mask"]').click();
      await page.waitForTimeout(100);

      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', 0.7);
      await setSlider('hue', 25);
      await ensureSectionOpen('Light', 'section-presence');
      await setSlider('presence-clarity', 30);

      await page.locator('button[data-testid="section-basic-reset"]').click();
      await page.waitForTimeout(150);

      const r = await lastRenderedRecipe();
      assert.equal(r.exposure, 1.0, 'Global exposure must stay 1.0 after mask Basic reset');
      assert.equal(r.masks[0].adjustments.exposure, 0, 'Mask exposure must reset to 0');
      assert.equal(r.masks[0].layer?.hue ?? 0, 0, 'Mask layer.hue must reset to 0');
      assert.equal(r.masks[0].detail?.clarity, 30, 'Mask Presence clarity must stay 30');
    },
  );

  // 16. One slider release is one undo step labelled Masks; undo restores mask value and keeps target.
  await runAssertion(
    16,
    'Slider release is one undo step labelled Masks; undo restores mask value and keeps target',
    async () => {
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', 0.5);
      await page.waitForTimeout(150);
      await setSlider('exposure', 1.2);
      await page.waitForTimeout(150);

      await ensureSectionOpen('History', 'section-history');
      const newestLabel = (await page.locator('.history-item').first().innerText()).trim();
      assert.ok(
        newestLabel.toLowerCase().includes('masks'),
        `Expected newest history label to include "Masks", got "${newestLabel}"`,
      );

      await blurAll();
      await page.keyboard.press('Meta+z');
      await page.waitForTimeout(200);

      const targetName = (await page.locator('[data-testid="edit-target-name"]').textContent())?.trim();
      assert.equal(targetName, 'Radial 1', 'Target must stay on Radial 1 after undo');
      await selectTab('Light');
      const expAfterUndo = parseFloat(await page.locator('input[data-testid="exposure-number"]').inputValue());
      assert.equal(expAfterUndo, 0.5, `Exposure after undo must be 0.5, got ${expAfterUndo}`);
    },
  );

  // 17. Masks tab has no mask-exposure, mask-clarity or other adjustment slider, and no global-put-away;
  //     shape block (mask-editing) is present for the selected mask.
  await runAssertion(
    17,
    'Masks tab has no adjustment sliders or global-put-away; mask-editing shape block is present',
    async () => {
      await selectTab('Masks');
      assert.ok(await page.locator('[data-testid="mask-editing"]').isVisible(), 'mask-editing must be visible');
      for (const removed of [
        'global-put-away',
        'mask-detail-controls',
        'mask-exposure-slider',
        'mask-contrast-slider',
        'mask-clarity-slider',
        'mask-texture-slider',
        'mask-dehaze-slider',
        'mask-sharpness-slider',
      ]) {
        assert.equal(
          await page.locator(`[data-testid="${removed}"]`).count(),
          0,
          `Removed element ${removed} must not exist in DOM`,
        );
      }
    },
  );

  // 18. Done and target bar's Global button return target to Global; Escape stops painting first, then deselects.
  await runAssertion(
    18,
    'Done and target bar Global button return to Global; Escape stops painting first, then deselects',
    async () => {
      await selectTab('Masks');
      await page.locator('button[data-testid="mask-done"]').click();
      await page.waitForTimeout(80);
      assert.equal((await page.locator('[data-testid="edit-target"]').textContent())?.trim(), 'Global');

      // Re-select and test target bar Global button
      await page.locator('.mask-row button.mask-row__name').first().click();
      await page.waitForTimeout(80);
      assert.equal((await page.locator('[data-testid="edit-target-name"]').textContent())?.trim(), 'Radial 1');
      await page.locator('button[data-testid="edit-target-global"]').click();
      await page.waitForTimeout(80);
      assert.equal((await page.locator('[data-testid="edit-target"]').textContent())?.trim(), 'Global');

      // Re-select, start painting, Escape twice
      await page.locator('.mask-row button.mask-row__name').first().click();
      await page.locator('button[data-testid="brush-paint"]').click();
      assert.equal(await page.locator('button[data-testid="brush-paint"]').getAttribute('aria-pressed'), 'true');
      await blurAll();
      await page.keyboard.press('Escape');
      await page.waitForTimeout(60);
      assert.equal(await page.locator('button[data-testid="brush-paint"]').getAttribute('aria-pressed'), 'false', 'First Esc must stop painting');
      assert.equal((await page.locator('[data-testid="edit-target-name"]').textContent())?.trim(), 'Radial 1', 'First Esc must keep mask targeted');
      await page.keyboard.press('Escape');
      await page.waitForTimeout(60);
      assert.equal((await page.locator('[data-testid="edit-target"]').textContent())?.trim(), 'Global', 'Second Esc must return target to Global');
    },
  );

  // 19. Saving a photograph with targeted LUT, curve and clarity on a mask writes them in save payload;
  //     a mask with nothing in its layer sends no layer.
  await runAssertion(
    19,
    'Save payload writes mask LUT, curve and clarity; empty-layer mask sends no layer',
    async () => {
      await openPhoto('/Volumes/Photos/mask_layers_save.jpg');
      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-radial-mask"]').click();
      await page.waitForTimeout(100);

      // Targeted LUT
      await ensureSectionOpen('Colour', 'section-look');
      await page.locator('select[data-testid="lut-select"]').selectOption('sha_velvia_456');
      await page.waitForTimeout(100);

      // Targeted curve point
      await ensureSectionOpen('Light', 'section-tone-curve');
      const graph19 = page.locator('[data-testid="curve-graph"]');
      await graph19.scrollIntoViewIfNeeded();
      const gbox = await graph19.boundingBox();
      await page.mouse.click(gbox.x + gbox.width * 0.5, gbox.y + gbox.height * 0.35);
      await page.waitForTimeout(100);

      // Targeted clarity
      await ensureSectionOpen('Light', 'section-presence');
      await setSlider('presence-clarity', 22);

      // Add second mask with nothing in its layer (only local exposure)
      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-linear-mask"]').click();
      await page.waitForTimeout(100);
      await ensureSectionOpen('Light', 'section-basic');
      await setSlider('exposure', 0.3);

      await page.waitForTimeout(450); // wait for debounced save
      const saved = await page.evaluate(() => window.__STUB__.lastSavedRecipe);
      assert.ok(saved?.masks?.length === 2, `Expected 2 masks in save payload, got ${saved?.masks?.length}`);

      const m0 = saved.masks[0];
      assert.equal(m0.layer?.lut?.name, 'Velvia_Vivid', 'Saved mask 0 must carry layer.lut');
      assert.ok(Array.isArray(m0.layer?.curves?.luma) && m0.layer.curves.luma.length === 3, 'Saved mask 0 must carry layer.curves');
      assert.equal(m0.detail?.clarity, 22, 'Saved mask 0 must carry detail.clarity 22');

      const m1 = saved.masks[1];
      assert.equal('layer' in m1 && m1.layer !== undefined, false, `Mask with empty layer must omit layer, got ${JSON.stringify(m1.layer)}`);
    },
  );

  // 20. Eight masks can be added; add buttons are disabled at eight.
  await runAssertion(
    20,
    'Eight masks can be added; add buttons are disabled at eight',
    async () => {
      await openPhoto('/Volumes/Photos/mask_layers_limit.jpg');
      await ensureSectionOpen('Masks', 'section-masks');
      for (let i = 0; i < 8; i++) {
        assert.equal(
          await page.locator('button[data-testid="add-linear-mask"]').isDisabled(),
          false,
          `add-linear-mask should be enabled before mask ${i + 1}`,
        );
        await page.locator('button[data-testid="add-linear-mask"]').click();
        await page.waitForTimeout(60);
      }
      const r = await lastRenderedRecipe();
      assert.equal(r.masks.length, 8, `Expected 8 masks, got ${r.masks.length}`);
      for (const btnId of ['add-linear-mask', 'add-radial-mask', 'add-brush-mask', 'add-luminance-mask', 'add-colour-mask']) {
        assert.equal(
          await page.locator(`button[data-testid="${btnId}"]`).isDisabled(),
          true,
          `${btnId} must be disabled at 8 masks`,
        );
      }
      assert.ok(await page.locator('[data-testid="mask-limit"]').isVisible(), 'mask-limit note must be visible at 8 masks');
    },
  );

  // 21. Target bar and its button are at least 32 px tall; nothing in adjustment-panel is clipped
  //     at 1024 x 768 with a mask targeted. Screenshot to layout-proof/.
  await runAssertion(
    21,
    'Target bar and button >= 32 px tall; nothing clipped at 1024x768 with mask targeted; screenshot saved',
    async () => {
      await page.setViewportSize({ width: 1024, height: 768 });
      await page.waitForTimeout(150);

      await selectTab('Light');
      await page.waitForTimeout(100);

      const barBox = await page.locator('[data-testid="edit-target"]').boundingBox();
      const btnBox = await page.locator('button[data-testid="edit-target-global"]').boundingBox();
      assert.ok(barBox && barBox.height >= 31.5, `Target bar height must be >= 32px, got ${barBox?.height}`);
      assert.ok(btnBox && btnBox.height >= 31.5, `Target bar Global button height must be >= 32px, got ${btnBox?.height}`);

      // Check for horizontal clipping inside .adjustment-panel across Light, Colour, Detail and Masks
      for (const tabName of ['Light', 'Colour', 'Detail', 'Masks']) {
        await selectTab(tabName);
        const clipped = await page.evaluate(() => {
          const offenders = [];
          const panel = document.querySelector('.adjustment-panel');
          if (!panel) return [{ reason: 'no .adjustment-panel' }];
          const elements = panel.querySelectorAll('button, input, select, textarea, label, canvas, svg');
          for (const el of elements) {
            const rect = el.getBoundingClientRect();
            if (rect.width <= 0 || rect.height <= 0) continue;
            let ancestor = el.parentElement;
            let clipAncestor = null;
            while (ancestor) {
              const st = window.getComputedStyle(ancestor);
              if (['auto', 'scroll', 'hidden', 'clip'].includes(st.overflow) || ['auto', 'scroll', 'hidden', 'clip'].includes(st.overflowX)) {
                clipAncestor = ancestor;
                break;
              }
              ancestor = ancestor.parentElement;
            }
            if (clipAncestor) {
              const aRect = clipAncestor.getBoundingClientRect();
              if (rect.left < aRect.left - 1.5 || rect.right > aRect.right + 1.5) {
                offenders.push({
                  tag: el.tagName.toLowerCase(),
                  testId: el.getAttribute('data-testid') || el.className,
                  rect: { left: Math.round(rect.left), right: Math.round(rect.right) },
                  ancestor: { left: Math.round(aRect.left), right: Math.round(aRect.right) },
                });
              }
            }
          }
          return offenders;
        });
        assert.equal(
          clipped.length,
          0,
          `Clipped controls on ${tabName} tab at 1024x768: ${JSON.stringify(clipped)}`,
        );
      }

      await selectTab('Light');
      const shotPath = join(OUT, 'mask-layers.png');
      await page.screenshot({ path: shotPath, fullPage: false });
      assert.ok(existsSync(shotPath), `Screenshot ${shotPath} must exist`);
      console.log(`  Screenshot saved to ${shotPath}`);
    },
  );

  // 22. ML-5: With a layered mask, a 960 px Drag frame and the 2560 px Settle frame that
  //     follows display at the same on-screen size and position (within 1 px), zoom % is
  //     unchanged, and the coverage overlay box equals the image's.
  await runAssertion(
    22,
    'ML-5: layered mask 960 px Drag and 2560 px Settle match on screen within 1 px, zoom % unchanged, coverage box matches image',
    async () => {
      await page.setViewportSize({ width: 1440, height: 900 });
      await openPhoto('/Volumes/Photos/mask_layers_ml5.jpg');

      await ensureSectionOpen('Masks', 'section-masks');
      await page.locator('button[data-testid="add-radial-mask"]').click();
      await page.waitForTimeout(120);
      await page.locator('button[data-testid="mask-show-overlay"]').click();
      await page.waitForTimeout(120);

      // Add a layer tool (LUT) so Drag uses the 960 px light proxy
      await ensureSectionOpen('Colour', 'section-look');
      await page.locator('select[data-testid="lut-select"]').selectOption('sha_provia_123');
      await page.waitForTimeout(150);

      await ensureSectionOpen('Light', 'section-basic');
      const slider = page.locator('input[data-testid="exposure-slider"]');
      await slider.waitFor({ state: 'visible' });

      const waitNextPainted = (expectedStage) =>
        page.evaluate(
          (stage) =>
            new Promise((resolve, reject) => {
              const canvas = document.querySelector('canvas[data-testid="edit-canvas"]');
              if (!canvas) return reject(new Error('edit-canvas missing'));
              const timer = setTimeout(() => reject(new Error(`Timed out waiting for ${stage}`)), 5000);
              const handler = (ev) => {
                const detail = ev.detail;
                if (detail?.stage === stage) {
                  clearTimeout(timer);
                  canvas.removeEventListener('frame-painted', handler);
                  // Let Vue flush reactive layout + async mask coverage paint
                  requestAnimationFrame(() =>
                    requestAnimationFrame(() => resolve(detail)),
                  );
                }
              };
              canvas.addEventListener('frame-painted', handler);
            }),
          expectedStage,
        );

      const readLayout = () =>
        page.evaluate(() => {
          const img = document.querySelector('canvas[data-testid="edit-canvas"]');
          const cov = document.querySelector('canvas[data-testid="mask-coverage"]');
          const zoom = document.querySelector('[data-testid="zoom-readout"]')?.textContent?.trim() ?? '';
          const iRect = img.getBoundingClientRect();
          const cRect = cov.getBoundingClientRect();
          return {
            frameW: img.width,
            frameH: img.height,
            covW: cov.width,
            covH: cov.height,
            covVisible: getComputedStyle(cov).display !== 'none',
            imgBox: { x: iRect.x, y: iRect.y, w: iRect.width, h: iRect.height },
            covBox: { x: cRect.x, y: cRect.y, w: cRect.width, h: cRect.height },
            zoom,
          };
        });

      // Trigger Drag only (input without change)
      const dragWait = waitNextPainted('Drag');
      await slider.evaluate((el) => {
        el.value = '0.6';
        el.dispatchEvent(new Event('input', { bubbles: true }));
      });
      await dragWait;
      await page.waitForTimeout(80);
      const dragState = await readLayout();

      // Trigger Settle (change)
      const settleWait = waitNextPainted('Settle');
      await slider.evaluate((el) => {
        el.value = '0.6';
        el.dispatchEvent(new Event('change', { bubbles: true }));
      });
      await settleWait;
      await page.waitForTimeout(80);
      const settleState = await readLayout();

      assert.equal(dragState.frameW, 960, `Layered mask Drag width must be 960, got ${dragState.frameW}`);
      assert.equal(dragState.frameH, 640, `Layered mask Drag height must be 640, got ${dragState.frameH}`);
      assert.equal(settleState.frameW, 2560, `Settle width must be 2560, got ${settleState.frameW}`);
      assert.equal(settleState.frameH, 1708, `Settle height must be 1708, got ${settleState.frameH}`);

      assert.equal(
        dragState.zoom,
        settleState.zoom,
        `Zoom readout must not change between 960 Drag (${dragState.zoom}) and Settle (${settleState.zoom})`,
      );

      for (const k of ['x', 'y', 'w', 'h']) {
        assert.ok(
          Math.abs(dragState.imgBox[k] - settleState.imgBox[k]) <= 1.0,
          `Image ${k} shifted between Drag (${dragState.imgBox[k]}) and Settle (${settleState.imgBox[k]})`,
        );
      }

      assert.ok(dragState.covVisible && settleState.covVisible, 'Coverage overlay must be visible');
      assert.equal(dragState.covW, 960, `Drag coverage canvas width must be 960, got ${dragState.covW}`);
      assert.equal(dragState.covH, 640, `Drag coverage canvas height must be 640, got ${dragState.covH}`);
      assert.equal(settleState.covW, 2560, `Settle coverage canvas width must be 2560, got ${settleState.covW}`);
      assert.equal(settleState.covH, 1708, `Settle coverage canvas height must be 1708, got ${settleState.covH}`);

      for (const [label, st] of [['Drag', dragState], ['Settle', settleState]]) {
        for (const k of ['x', 'y', 'w', 'h']) {
          assert.ok(
            Math.abs(st.covBox[k] - st.imgBox[k]) <= 1.0,
            `${label} coverage ${k} (${st.covBox[k]}) must match image ${k} (${st.imgBox[k]})`,
          );
        }
      }
    },
  );

  // 23. ML-5: Cropped recipe without layered masks: 1280 Drag and 2560 Settle display at the
  //     same on-screen size and position (within 1 px) and keep the same zoom percentage.
  await runAssertion(
    23,
    'ML-5: cropped unlayered recipe keeps 1280 Drag and 2560 Settle at same size, position and zoom %',
    async () => {
      await openPhoto('/Volumes/Photos/crop_test.jpg');
      await ensureSectionOpen('Light', 'section-basic');
      const slider = page.locator('input[data-testid="exposure-slider"]');
      await slider.waitFor({ state: 'visible' });

      const waitNextPainted = (expectedStage) =>
        page.evaluate(
          (stage) =>
            new Promise((resolve, reject) => {
              const canvas = document.querySelector('canvas[data-testid="edit-canvas"]');
              if (!canvas) return reject(new Error('edit-canvas missing'));
              const timer = setTimeout(() => reject(new Error(`Timed out waiting for ${stage}`)), 5000);
              const handler = (ev) => {
                if (ev.detail?.stage === stage) {
                  clearTimeout(timer);
                  canvas.removeEventListener('frame-painted', handler);
                  requestAnimationFrame(() => requestAnimationFrame(() => resolve(ev.detail)));
                }
              };
              canvas.addEventListener('frame-painted', handler);
            }),
          expectedStage,
        );

      const readCropLayout = () =>
        page.evaluate(() => {
          const img = document.querySelector('canvas[data-testid="edit-canvas"]');
          const zoom = document.querySelector('[data-testid="zoom-readout"]')?.textContent?.trim() ?? '';
          const r = img.getBoundingClientRect();
          return {
            frameW: img.width,
            frameH: img.height,
            box: { x: r.x, y: r.y, w: r.width, h: r.height },
            zoom,
          };
        });

      const dragWait = waitNextPainted('Drag');
      await slider.evaluate((el) => {
        el.value = '0.4';
        el.dispatchEvent(new Event('input', { bubbles: true }));
      });
      await dragWait;
      const dragCrop = await readCropLayout();

      const settleWait = waitNextPainted('Settle');
      await slider.evaluate((el) => {
        el.value = '0.4';
        el.dispatchEvent(new Event('change', { bubbles: true }));
      });
      await settleWait;
      const settleCrop = await readCropLayout();

      assert.equal(dragCrop.frameW, 512, `Cropped unlayered Drag width must be 512 (40% of 1280), got ${dragCrop.frameW}`);
      assert.equal(settleCrop.frameW, 1024, `Cropped Settle width must be 1024 (40% of 2560), got ${settleCrop.frameW}`);
      assert.equal(
        dragCrop.zoom,
        settleCrop.zoom,
        `Zoom readout must not change between cropped 1280 Drag (${dragCrop.zoom}) and Settle (${settleCrop.zoom})`,
      );
      for (const k of ['x', 'y', 'w', 'h']) {
        assert.ok(
          Math.abs(dragCrop.box[k] - settleCrop.box[k]) <= 1.0,
          `Cropped image ${k} shifted between Drag (${dragCrop.box[k]}) and Settle (${settleCrop.box[k]})`,
        );
      }
    },
  );
} finally {
  await browser.close();
  await server.close();
}

console.log('\n--- check:mask-layers Summary ---');
console.log(`Assertions executed: ${assertionsRun}/23`);
if (failures.length > 0) {
  console.error(`FAILURES (${failures.length}):`);
  for (const f of failures) {
    console.error(`  - Assertion ${f.assertion}: ${f.message}`);
  }
  process.exit(1);
} else {
  console.log('ALL 23 ASSERTIONS PASSED');
}

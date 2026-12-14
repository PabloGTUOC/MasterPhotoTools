/**
 * RP-1 Develop acceptance & verification script in a real headless browser.
 *
 * Checks (from RP-1.md and Review Round 1):
 * 1. Six stubbed RAWs give six thumbnails, zero overlap in thumbnail requests.
 * 2. The picker offers None, 5 Fujifilm, 7 Ricoh, and stubbed LUTs (using the 12 shipped looks).
 * 3. A look on one selected photograph changes that photograph alone; after Select all it changes all six.
 *    Thumbnails show the display name ("Positive Film"), not internal id.
 * 4. The items sent to plan_develop carry the exact builtin:<id> strings and exposures.
 * 5. With a slow first preview response and a fast second, the second stays on screen (assert naturalWidth).
 * 6. Develop is disabled before the dry run and after any change to a look, an exposure or the format, with the reason visible.
 * 7. A stubbed skip is listed with its reason; cancel calls the job cancel; the summary shows its counts.
 * 8. Unmounting and remounting the view keeps folder, assignments, and selection.
 * 9. Every control is at least 40 px. Write a screenshot to layout-proof/develop.png. Assert naturalWidth > 0 on thumbnails and preview.
 * 10. During a burst of ten exposure changes against a slow stub, no two preview requests overlap, at most two are sent, and the last carries the final exposure.
 * 11. Assigning a look, then changing to a folder with a file of the same name, shows that file with no look.
 * 12. Unmounting and remounting while thumbnails load gives no overlapping thumbnail requests.
 * 13. Remounting during a run shows its progress and keeps Develop disabled.
 * 14. With Selected only, the items sent to plan_develop are exactly the selection, and changing the selection locks Develop.
 * 15. During an exposure drag the requests carry draft: true, and the release sends one with draft: false and the final exposure.
 * 16. The picker has a Kodak film group of 13 and a Fujifilm film group of 5, and the existing groups are unchanged.
 * 17. The Grain select is hidden for a camera look or LUT, shown with Fine for a film look; the credit line shows with it.
 * 18. Changing grain disables Run until a new dry run, and that dry run's items carry the grain.
 * 19. Changing grain sends a new preview request carrying look: "film:..." and the grain.
 * 20. A new photograph's Noise reduction slider shows 25, and it is visible for a camera look and for a film look.
 * 21. Changing it disables Run until a new dry run, and that dry run's items carry the new noise_reduction.
 * 22. Changing it sends a new preview request carrying noise_reduction.
 * 23. An unassigned photograph ("None (neutral)") is sent to the dry run as "neutral"; "Skip" sends null (DV-7).
 * 24. JPEG + TIFF, a long edge and an output folder each lock Run until a new dry run, which carries them (DV-7).
 * 25. The destination note names the chosen output folder (DV-7).
 * 26. A running job shows the time per photograph and the time left (DV-8).
 * 27. "Save as LUT" and its checkbox show only for a film look; the checkbox is ticked for 500T, not Portra 400 (DV-6).
 * 28. Saving calls saveFilmLut with the folder, the stock and the balance, and shows the returned path (DV-6).
 * 29. Saving a LUT leaves Run enabled after a dry run (DV-6).
 * 30. Lens correction is on for a new photograph, reaches the dry run and the preview, and turning it off locks Run (DV-9).
 * 31. Capture sharpening shows 50 for a new photograph, reaches the dry run, and changing it locks Run (DV-10).
 * 32. The preview uses the window: at 1280x900 >= 520x520, at 1920x1080 >= 1150x700, naturalWidth > 0 (DV-17).
 * 33. The filmstrip and the settings divider (UI-7).
 * 34. Enlarge opens full-window overlay with naturalWidth > 0; Escape and Close button close it (DV-17).
 */

import { existsSync, mkdirSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath, URL } from 'node:url';
import { createServer } from 'vite';
import vue from '@vitejs/plugin-vue';
import { chromium } from 'playwright';
import { measureControl } from './lib/control-size.mjs';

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
const harness = fileURLToPath(new URL('./develop-harness', import.meta.url));
const stubApi = fileURLToPath(new URL('./develop-harness/stub-api.ts', import.meta.url));
const hostSrc = fileURLToPath(new URL('../src', import.meta.url));

console.log('Starting Vite harness server for Develop view...');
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
  viewport: { width: 1280, height: 900 },
  deviceScaleFactor: 2,
});

const failures = [];

try {
  await page.goto(base, { waitUntil: 'networkidle' });
  await page.waitForTimeout(200);

  // -------------------------------------------------------------------------
  // 1. Six stubbed RAWs give six thumbnails, zero overlap
  // -------------------------------------------------------------------------
  console.log('1. Checking folder loading, six thumbnails, and zero overlap in thumbnail requests...');
  const folderInput = page.locator('input[placeholder="/path/to/raw/photos"]');
  await folderInput.fill('/Volumes/Photos/RAW');
  await folderInput.press('Enter');

  // Wait for all 6 thumbnails to load
  await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 3000 });
  await page.waitForTimeout(300);

  const thumbCount = await page.locator('.thumbnail-card').count();
  if (thumbCount !== 6) {
    failures.push(`Expected 6 thumbnail cards, got ${thumbCount}`);
  }

  const thumbReqs = await page.evaluate(() => window.__DEVELOP_STUB__.thumbnailRequests);
  const maxConcurrentThumbs = await page.evaluate(
    () => window.__DEVELOP_STUB__.maxConcurrentThumbnailRequests,
  );
  console.log(`  Thumbnail requests: ${thumbReqs.length}, max concurrent: ${maxConcurrentThumbs}`);

  if (thumbReqs.length !== 6) {
    failures.push(`Expected 6 thumbnail requests, got ${thumbReqs.length}`);
  }
  if (maxConcurrentThumbs > 1) {
    failures.push(
      `Thumbnail requests must be sequential (zero overlap); max concurrent was ${maxConcurrentThumbs}`,
    );
  }

  // -------------------------------------------------------------------------
  // 2. Look picker groups: None, 5 Fujifilm, 7 Ricoh, stubbed LUTs (12 shipped looks)
  // -------------------------------------------------------------------------
  console.log('2. Checking look picker groups (12 shipped looks)...');
  const lookSelect = page.locator('[data-testid="look-select"]');

  const neutralOptions = await lookSelect.locator('optgroup[label="Neutral"] option').count();
  const fujiOptions = await lookSelect.locator('optgroup[label="Fujifilm"] option').count();
  const ricohOptions = await lookSelect.locator('optgroup[label="Ricoh"] option').count();
  const lutOptions = await lookSelect.locator('optgroup[label="My LUTs"] option').count();

  console.log(
    `  Picker counts: Neutral=${neutralOptions}, Fuji=${fujiOptions}, Ricoh=${ricohOptions}, LUTs=${lutOptions}`,
  );

  if (neutralOptions < 1) {
    failures.push('Picker must offer None (neutral)');
  }
  if (fujiOptions !== 5) {
    failures.push(`Picker must offer exactly 5 Fujifilm looks, got ${fujiOptions}`);
  }
  if (ricohOptions !== 7) {
    failures.push(`Picker must offer exactly 7 Ricoh looks, got ${ricohOptions}`);
  }
  if (lutOptions !== 2) {
    failures.push(`Picker must offer 2 stubbed LUTs, got ${lutOptions}`);
  }

  // -------------------------------------------------------------------------
  // 3. Single photo look assignment vs Select all; Display name on thumbnails
  // -------------------------------------------------------------------------
  console.log('3. Checking look assignment to single selection vs Select all and display names...');
  // Photo 1 is currently selected
  await page.selectOption('[data-testid="look-select"]', 'builtin:fujifilm-classic-chrome');
  await page.waitForTimeout(100);

  const card1Look = await page
    .locator('.thumbnail-card[data-filename="DSCF0001.RAF"] .thumb-look')
    .innerText();
  const card2Look = await page
    .locator('.thumbnail-card[data-filename="DSCF0002.RAF"] .thumb-look')
    .innerText();

  if (card1Look !== 'Classic Chrome') {
    failures.push(
      `Photo 1 should show display name "Classic Chrome", got: "${card1Look}"`,
    );
  }
  if (card2Look !== 'Neutral (Apple)') {
    failures.push(`Photo 2 should show display name "Neutral (Apple)", got: "${card2Look}"`);
  }

  // Click Select all and assign Ricoh Positive Film to all
  const selectAllBtn = page.locator('[data-testid="select-all-button"]');
  await selectAllBtn.click();
  await page.waitForTimeout(100);

  await page.selectOption('[data-testid="look-select"]', 'builtin:ricoh-positive-film');
  await page.waitForTimeout(100);

  const allLooks = await page.$$eval('.thumbnail-card .thumb-look', (els) =>
    els.map((el) => el.textContent?.trim()),
  );
  const allRicoh = allLooks.every((l) => l === 'Positive Film');
  if (!allRicoh) {
    failures.push(
      `Select all should assign "Positive Film" display name to all 6 photos; got: ${JSON.stringify(allLooks)}`,
    );
  }

  // -------------------------------------------------------------------------
  // 4. Exact items sent to plan_develop (builtin:<id> strings and exposures)
  // -------------------------------------------------------------------------
  console.log('4. Checking plan_develop items with exact builtin:<id> and exposures...');
  // Select single photo 1 and adjust exposure
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.waitForTimeout(100);

  await page.getByRole('tab', { name: 'Light' }).click();
  const exposureInput = page.locator('[data-testid="exposure-slider-number"]');
  await exposureInput.fill('1.5');
  await exposureInput.dispatchEvent('change');
  await page.waitForTimeout(100);

  const dryRunBtn = page.locator('[data-testid="dry-run-button"]');
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });

  const plannedItems = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  if (!plannedItems || plannedItems.length !== 6) {
    failures.push(`Expected 6 planned items, got: ${JSON.stringify(plannedItems)}`);
  } else {
    const item1 = plannedItems.find((it) => it.name === 'DSCF0001.RAF');
    const item2 = plannedItems.find((it) => it.name === 'DSCF0002.RAF');

    if (item1?.look !== 'builtin:ricoh-positive-film' || item1?.exposure_ev !== 1.5) {
      failures.push(
        `DSCF0001.RAF should have look="builtin:ricoh-positive-film" and exposure_ev=1.5; got ${JSON.stringify(item1)}`,
      );
    }
    if (item2?.look !== 'builtin:ricoh-positive-film' || item2?.exposure_ev !== 0.0) {
      failures.push(
        `DSCF0002.RAF should have look="builtin:ricoh-positive-film" and exposure_ev=0.0; got ${JSON.stringify(item2)}`,
      );
    }
  }

  // -------------------------------------------------------------------------
  // 5. Stale preview discarded (latest-wins discipline)
  // -------------------------------------------------------------------------
  console.log('5. Checking latest-wins preview rendering...');
  const currentPreviewCalls = await page.evaluate(
    () => window.__DEVELOP_STUB__.previewCallCount,
  );
  // Call 1: slow response (250ms), returns 64x64 JPEG
  // Call 2: fast response (20ms), returns 80x64 JPEG
  await page.evaluate((c) => {
    window.__DEVELOP_STUB__.previewDelayMs[c + 1] = 250;
    window.__DEVELOP_STUB__.previewDelayMs[c + 2] = 20;
    window.__DEVELOP_STUB__.distinctPreviewCallIdx = c + 2;
  }, currentPreviewCalls);

  // Click photo 2, then immediately click photo 3
  await page.locator('.thumbnail-card[data-filename="DSCF0002.RAF"]').click();
  await page.locator('.thumbnail-card[data-filename="DSCF0003.RAF"]').click();

  // Wait for serialized calls to finish
  await page.waitForTimeout(400);

  const previewTitle = await page.locator('.preview-title').innerText();
  if (!previewTitle.includes('DSCF0003.RAF')) {
    failures.push(
      `Latest preview title should be DSCF0003.RAF, got "${previewTitle}"`,
    );
  }

  // Verify the preview image displayed has width 80 (from call 2), not 64 (from call 1)
  const displayedNaturalWidth = await page.evaluate(() => {
    const img = document.querySelector('[data-testid="preview-image"]');
    return img ? img.naturalWidth : 0;
  });

  console.log(
    `  Preview naturalWidth: ${displayedNaturalWidth} (expected second call: 80, stale first: 64)`,
  );
  if (displayedNaturalWidth !== 80) {
    failures.push(
      `Latest-wins preview failed: expected naturalWidth 80, got ${displayedNaturalWidth}`,
    );
  }

  // -------------------------------------------------------------------------
  // 6. Lock discipline: Develop disabled before dry run and after any change
  // -------------------------------------------------------------------------
  console.log('6. Checking lock discipline and gate explanations...');
  const runBtn = page.locator('[data-testid="run-button"]');
  const gateExpl = page.locator('[data-testid="gate-explanation"]');

  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });

  if (await runBtn.isDisabled()) {
    failures.push('Run button should be enabled immediately after a dry run');
  }

  // 6a. Change look
  console.log('  Testing lock on look change...');
  await page.getByRole('tab', { name: 'Look' }).click();
  await page.selectOption('[data-testid="look-select"]', 'builtin:fujifilm-provia');
  await page.waitForTimeout(100);

  if (!(await runBtn.isDisabled())) {
    failures.push('Run button must be disabled after look change');
  }
  const lookChangeReason = await gateExpl.innerText();
  if (!lookChangeReason.includes('Settings have changed')) {
    failures.push(
      `Expected settings changed explanation, got: "${lookChangeReason}"`,
    );
  }

  // Re-run dry run to clear
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });
  if (await runBtn.isDisabled()) {
    failures.push('Run button should be re-enabled after dry run');
  }

  // 6b. Change exposure
  console.log('  Testing lock on exposure change...');
  await page.getByRole('tab', { name: 'Light' }).click();
  await exposureInput.fill('-1.0');
  await exposureInput.dispatchEvent('change');
  await page.waitForTimeout(100);

  if (!(await runBtn.isDisabled())) {
    failures.push('Run button must be disabled after exposure change');
  }
  const exposureChangeReason = await gateExpl.innerText();
  if (!exposureChangeReason.includes('Settings have changed')) {
    failures.push(
      `Expected settings changed explanation, got: "${exposureChangeReason}"`,
    );
  }

  // Re-run dry run to clear
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });

  // 6c. Change format
  console.log('  Testing lock on format change...');
  await page.getByRole('tab', { name: 'Output' }).click();
  const tiffRadio = page.locator('[data-testid="format-tiff"]');
  await tiffRadio.click();
  await page.waitForTimeout(100);

  if (!(await runBtn.isDisabled())) {
    failures.push('Run button must be disabled after format change');
  }
  const formatChangeReason = await gateExpl.innerText();
  if (!formatChangeReason.includes('Settings have changed')) {
    failures.push(
      `Expected settings changed explanation, got: "${formatChangeReason}"`,
    );
  }

  // Re-run dry run to unlock for item 7
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });
  if (await runBtn.isDisabled()) {
    failures.push('Run button should be enabled after format dry run');
  }

  // -------------------------------------------------------------------------
  // 7. Stubbed skip listed with reason, cancel calls cancel, summary shows counts
  // -------------------------------------------------------------------------
  console.log('7. Checking skipped items, job cancellation, and summary counts...');
  const skippedSection = page.locator('[data-testid="skipped-section"]');
  const skippedText = await skippedSection.innerText();

  if (!skippedText.includes('DSCF0006.RAF') || !skippedText.includes('already developed')) {
    failures.push(`Expected skip listing for DSCF0006.RAF with reason, got: "${skippedText}"`);
  }

  // Click Develop to start job
  await runBtn.click();
  const cancelBtn = page.locator('button.ghost.danger', { hasText: 'Cancel' });
  await cancelBtn.waitFor({ state: 'visible', timeout: 3000 });
  await cancelBtn.click();

  // Wait for cancelled state in JobProgress
  const jobStateSpan = page.locator('.job-state[data-state="cancelled"]');
  await jobStateSpan.waitFor({ state: 'visible', timeout: 3000 });

  const jobMessage = page.locator('.job-message');
  await jobMessage.waitFor({ state: 'visible', timeout: 3000 });
  const summaryMessage = await jobMessage.innerText();
  console.log(`  Summary terminal message: "${summaryMessage}"`);

  if (!summaryMessage.includes('2 developed, 0 failed, 1 skipped')) {
    failures.push(
      `Expected summary counts "2 developed, 0 failed, 1 skipped", got: "${summaryMessage}"`,
    );
  }

  const wasCancelled = await page.evaluate(
    () => window.__DEVELOP_STUB__.cancelledJobIds.length > 0,
  );
  if (!wasCancelled) {
    failures.push('Expected cancelJob to be called on stub client');
  }

  // -------------------------------------------------------------------------
  // 8. Unmounting and remounting keeps folder, assignments, and selection
  // -------------------------------------------------------------------------
  console.log('8. Checking state persistence across view unmount and remount...');
  await page.evaluate(() => window.__unmountDevelop());
  await page.waitForSelector('#unmounted-marker', { timeout: 2000 });

  await page.evaluate(() => window.__remountDevelop());
  await page.waitForSelector('[data-testid="folder-change"]', { timeout: 2000 });
  await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 3000 });
  await page.waitForFunction(() => document.querySelectorAll('.thumb-img').length === 6, {
    timeout: 5000,
  });

  await page.locator('[data-testid="folder-change"]').click();
  await page.waitForSelector('[data-testid="develop-folder-input"]', { timeout: 2000 });
  const remountFolder = await folderInput.inputValue();
  if (remountFolder !== '/Volumes/Photos/RAW') {
    failures.push(`Expected folder "/Volumes/Photos/RAW" preserved, got: "${remountFolder}"`);
  }
  await page.locator('[data-testid="folder-done"]').click();

  const remountCard1Look = await page
    .locator('.thumbnail-card[data-filename="DSCF0001.RAF"] .thumb-look')
    .innerText();
  if (!remountCard1Look.includes('Positive Film')) {
    failures.push(
      `Expected photo 1 assignment "Positive Film" preserved across unmount, got: "${remountCard1Look}"`,
    );
  }

  const isCard3Selected = await page
    .locator('.thumbnail-card[data-filename="DSCF0003.RAF"]')
    .evaluate((el) => el.classList.contains('active'));
  if (!isCard3Selected) {
    failures.push('Expected selection of DSCF0003.RAF preserved across unmount');
  }

  // -------------------------------------------------------------------------
  // 9. Interactive touch targets >= 40px and naturalWidth > 0 image proof
  // -------------------------------------------------------------------------
  console.log('9. Auditing touch target heights (>= 40px) and image naturalWidth...');
  const interactiveHandles = await page.$$(
    'button, input[type="text"], input[type="number"], textarea, select, label.format-option, label.scope-option',
  );

  let under40Count = 0;
  for (const handle of interactiveHandles) {
    const isVisible = await handle.isVisible();
    if (!isVisible) continue;
    const box = await measureControl(handle);
    if (box && box.height < box.minSize) {
      const tag = await handle.evaluate(
        (el) => `${el.tagName.toLowerCase()}${el.className ? '.' + el.className : ''}`,
      );
      console.warn(`Control under ${box.minSize}px: <${tag}> height=${box.height}px`);
      under40Count++;
    }
  }
  if (under40Count > 0) {
    failures.push(`Found ${under40Count} interactive control(s) with height under 40px`);
  }

  // Assert naturalWidth > 0 on all visible thumbnails and preview image (RP-1 review item 7)
  const imageMetrics = await page.evaluate(() => {
    const thumbImgs = Array.from(document.querySelectorAll('.thumb-img')).map(
      (el) => el.naturalWidth,
    );
    const prev = document.querySelector('[data-testid="preview-image"]');
    return {
      thumbnails: thumbImgs,
      preview: prev ? prev.naturalWidth : 0,
    };
  });
  console.log(`  Thumbnail naturalWidths: ${JSON.stringify(imageMetrics.thumbnails)}, preview: ${imageMetrics.preview}`);

  if (imageMetrics.thumbnails.length !== 6 || imageMetrics.thumbnails.some((w) => w <= 0)) {
    failures.push(
      `Every thumbnail must render a valid image with naturalWidth > 0, got: ${JSON.stringify(imageMetrics.thumbnails)}`,
    );
  }
  if (imageMetrics.preview <= 0) {
    failures.push(`Preview image must have naturalWidth > 0, got: ${imageMetrics.preview}`);
  }

  const screenshotPath = join(OUT, 'develop.png');
  await page.screenshot({ path: screenshotPath, fullPage: true });
  console.log(`Wrote layout screenshot proof to ${screenshotPath}`);

  // -------------------------------------------------------------------------
  // 10. Exposure scrub burst serialization (RP-1 review item 1)
  // -------------------------------------------------------------------------
  console.log('10. Checking serialized preview requests during exposure slider scrub...');
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.previewRequests = [];
    window.__DEVELOP_STUB__.previewCallCount = 0;
    window.__DEVELOP_STUB__.maxConcurrentPreviewRequests = 0;
    window.__DEVELOP_STUB__.previewDelayMs = { 1: 100, 2: 100 };
  });

  // Photo 3 is selected; burst of 10 exposure changes
  await page.getByRole('tab', { name: 'Light' }).click();
  for (let i = 1; i <= 10; i++) {
    const val = (i * 0.2).toFixed(1);
    await exposureInput.fill(val);
    await exposureInput.dispatchEvent('change');
  }

  // Wait for in-flight and pending preview requests to settle
  await page.waitForTimeout(350);

  const burstRequests = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  const burstMaxConcurrent = await page.evaluate(
    () => window.__DEVELOP_STUB__.maxConcurrentPreviewRequests,
  );
  console.log(
    `  Burst preview requests: ${burstRequests.length}, max concurrent: ${burstMaxConcurrent}`,
  );

  if (burstMaxConcurrent > 1) {
    failures.push(
      `Preview requests during burst must not overlap; max concurrent was ${burstMaxConcurrent}`,
    );
  }
  if (burstRequests.length > 2) {
    failures.push(
      `During burst of 10 exposure changes, at most 2 preview requests should be sent, got ${burstRequests.length}`,
    );
  }
  const lastBurstReq = burstRequests[burstRequests.length - 1];
  if (!lastBurstReq || Math.abs(lastBurstReq.exposure_ev - 2.0) > 0.01) {
    failures.push(
      `Last preview request should carry final exposure 2.0, got: ${JSON.stringify(lastBurstReq)}`,
    );
  }

  // -------------------------------------------------------------------------
  // 11. Folder change clears assignments (RP-1 review item 2)
  // -------------------------------------------------------------------------
  console.log('11. Checking assignments cleared on folder change...');
  await page.locator('[data-testid="folder-change"]').click();
  await folderInput.fill('/Volumes/Photos/folder2');
  await folderInput.press('Enter');
  await page.waitForSelector('.thumbnail-card:nth-child(2)', { timeout: 3000 });
  await page.waitForTimeout(200);

  const folder2Card1Look = await page
    .locator('.thumbnail-card[data-filename="DSCF0001.RAF"] .thumb-look')
    .innerText();
  if (folder2Card1Look !== 'Neutral (Apple)') {
    failures.push(
      `Changing to folder with same-named file should show "Neutral (Apple)", got "${folder2Card1Look}"`,
    );
  }

  // Switch back to /Volumes/Photos/RAW
  await page.locator('[data-testid="folder-change"]').click();
  await folderInput.fill('/Volumes/Photos/RAW');
  await folderInput.press('Enter');
  await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 3000 });
  await page.waitForTimeout(200);

  // -------------------------------------------------------------------------
  // 12. Unmount/remount while thumbnails load gives no overlap (RP-1 review item 3)
  // -------------------------------------------------------------------------
  console.log('12. Checking unmount and remount during thumbnail loading...');
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.thumbnailDelayMs = 150;
    window.__DEVELOP_STUB__.maxConcurrentThumbnailRequests = 0;
    window.__DEVELOP_STUB__.thumbnailRequests = [];
  });

  // Trigger load by re-entering folder
  await page.locator('[data-testid="folder-change"]').click();
  await folderInput.fill('/Volumes/Photos/RAW');
  await folderInput.press('Enter');
  await page.waitForTimeout(30);

  // Unmount while loading
  await page.evaluate(() => window.__unmountDevelop());
  await page.waitForSelector('#unmounted-marker', { timeout: 2000 });
  await page.waitForTimeout(50);

  // Remount
  await page.evaluate(() => window.__remountDevelop());
  await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 4000 });
  await page.waitForTimeout(200);

  const unmountMaxConcurrentThumbs = await page.evaluate(
    () => window.__DEVELOP_STUB__.maxConcurrentThumbnailRequests,
  );
  if (unmountMaxConcurrentThumbs > 1) {
    failures.push(
      `Unmounting/remounting while thumbnails load must not cause overlapping requests; max was ${unmountMaxConcurrentThumbs}`,
    );
  }
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.thumbnailDelayMs = 20;
  });

  // -------------------------------------------------------------------------
  // 13. Remounting during a run shows progress & keeps Develop disabled (RP-1 review item 4)
  // -------------------------------------------------------------------------
  console.log('13. Checking running job persistence across remount...');
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });

  await runBtn.click();
  await page.waitForSelector('[data-testid="job-section"]', { timeout: 3000 });

  // Unmount while job is running
  await page.evaluate(() => window.__unmountDevelop());
  await page.waitForSelector('#unmounted-marker', { timeout: 2000 });

  // Remount
  await page.evaluate(() => window.__remountDevelop());
  await page.waitForSelector('[data-testid="folder-change"]', { timeout: 2000 });

  const jobSectionVisible = await page.locator('[data-testid="job-section"]').isVisible();
  if (!jobSectionVisible) {
    failures.push('JobProgress section must remain visible on remount during a running job');
  }
  const isDevelopDisabledDuringRun = await runBtn.isDisabled();
  if (!isDevelopDisabledDuringRun) {
    failures.push('Develop button must remain disabled during a running job after remount');
  }

  // Cancel job to settle
  const cancelBtnDuringRun = page.locator('button.ghost.danger', { hasText: 'Cancel' });
  if (await cancelBtnDuringRun.isVisible()) {
    await cancelBtnDuringRun.click();
  }
  await page.waitForTimeout(200);

  // -------------------------------------------------------------------------
  // 14. Scope: Selected only sends selection and locks on selection change (RP-1 review item 5)
  // -------------------------------------------------------------------------
  console.log('14. Checking scope toggle: Selected only items and lock on selection change...');
  const scopeSelected = page.locator('[data-testid="scope-selected"]');
  await scopeSelected.click();
  await page.waitForTimeout(100);

  // Select photo 1 and photo 2
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.locator('.thumbnail-card[data-filename="DSCF0002.RAF"]').click({ modifiers: ['Meta'] });
  await page.waitForTimeout(100);

  // Dry run with Selected only
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });

  const selectedPlannedItems = await page.evaluate(
    () => window.__DEVELOP_STUB__.lastPlanItems,
  );
  if (!selectedPlannedItems || selectedPlannedItems.length !== 2) {
    failures.push(
      `With Selected only, expected 2 planned items, got: ${JSON.stringify(selectedPlannedItems)}`,
    );
  } else {
    const names = selectedPlannedItems.map((it) => it.name).sort();
    if (names[0] !== 'DSCF0001.RAF' || names[1] !== 'DSCF0002.RAF') {
      failures.push(
        `With Selected only, expected [DSCF0001.RAF, DSCF0002.RAF], got: ${JSON.stringify(names)}`,
      );
    }
  }

  if (await runBtn.isDisabled()) {
    failures.push('Run button should be enabled after dry run with Selected only');
  }

  // Changing selection must lock Develop
  await page.locator('.thumbnail-card[data-filename="DSCF0003.RAF"]').click();
  await page.waitForTimeout(100);

  if (!(await runBtn.isDisabled())) {
    failures.push('Changing selection under Selected only must lock Develop');
  }
  const selectionChangeReason = await gateExpl.innerText();
  if (!selectionChangeReason.includes('Settings have changed')) {
    failures.push(
      `Expected settings changed explanation when selection changes under Selected only, got: "${selectionChangeReason}"`,
    );
  }

  // -------------------------------------------------------------------------
  // 15. Exposure drag requests draft: true, release sends draft: false (RP-12)
  // -------------------------------------------------------------------------
  console.log('15. Checking exposure drag carries draft: true and release sends draft: false...');
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.previewRequests = [];
    window.__DEVELOP_STUB__.previewDelayMs = { 1: 50, 2: 50 };
  });

  const exposureRange = page.locator('[data-testid="exposure-slider-slider"]');
  // Simulate scrubbing/dragging with input events
  for (let i = 1; i <= 3; i++) {
    const val = (i * 0.3).toFixed(1);
    await exposureRange.evaluate((el, v) => {
      el.value = v;
      el.dispatchEvent(new Event('input', { bubbles: true }));
    }, val);
    await page.waitForTimeout(30);
  }

  // Release with change event at final exposure 1.5
  await exposureRange.evaluate((el) => {
    el.value = '1.5';
    el.dispatchEvent(new Event('change', { bubbles: true }));
  });
  await page.waitForTimeout(300);

  const dragRequests = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  console.log(`  Drag/release preview requests: ${JSON.stringify(dragRequests)}`);

  const hasDraftTrue = dragRequests.some((r) => r.draft === true);
  if (!hasDraftTrue) {
    failures.push(
      `During an exposure drag the requests carry draft: true; none found in: ${JSON.stringify(dragRequests)}`,
    );
  }

  const lastReq = dragRequests[dragRequests.length - 1];
  if (!lastReq || lastReq.draft !== false || Math.abs(lastReq.exposure_ev - 1.5) > 0.01) {
    failures.push(
      `The release must send one with draft: false and the final exposure (1.5), got: ${JSON.stringify(lastReq)}`,
    );
  }

  // -------------------------------------------------------------------------
  // 16. Film groups (Colour negative, Slide, Motion picture, Black and white), existing groups unchanged (QL-1b)
  // -------------------------------------------------------------------------
  console.log('16. Checking look picker film groups and existing groups...');
  await page.getByRole('tab', { name: 'Look' }).click();
  const optgroupLabels = await lookSelect.locator('optgroup').evaluateAll((els) =>
    els.map((el) => el.getAttribute('label')),
  );
  const expectedFilmGroups = ['Colour negative', 'Slide', 'Motion picture', 'Black and white'];
  const filmGroupIndices = expectedFilmGroups.map((g) => optgroupLabels.indexOf(g));
  if (filmGroupIndices.some((idx) => idx === -1)) {
    failures.push(`Picker missing film group(s); got optgroups=${JSON.stringify(optgroupLabels)}`);
  } else {
    for (let i = 1; i < filmGroupIndices.length; i++) {
      if (filmGroupIndices[i] <= filmGroupIndices[i - 1]) {
        failures.push(
          `Film groups must appear in order ${JSON.stringify(expectedFilmGroups)}, got ${JSON.stringify(optgroupLabels)}`,
        );
        break;
      }
    }
  }
  const v3UnderMotionPicture = await lookSelect
    .locator('optgroup[label="Motion picture"] option', { hasText: 'Kodak Vision3 250D' })
    .count();
  const trixUnderBw = await lookSelect
    .locator('optgroup[label="Black and white"] option', { hasText: 'Kodak Tri-X 400 (experimental)' })
    .count();
  if (v3UnderMotionPicture !== 1) {
    failures.push(`Expected Kodak Vision3 250D under Motion picture, got ${v3UnderMotionPicture}`);
  }
  if (trixUnderBw !== 1) {
    failures.push(`Expected Kodak Tri-X 400 (experimental) under Black and white, got ${trixUnderBw}`);
  }
  const neutralOptions16 = await lookSelect.locator('optgroup[label="Neutral"] option').count();
  const fujiOptions16 = await lookSelect.locator('optgroup[label="Fujifilm"] option').count();
  const ricohOptions16 = await lookSelect.locator('optgroup[label="Ricoh"] option').count();
  const lutOptions16 = await lookSelect.locator('optgroup[label="My LUTs"] option').count();

  console.log(
    `  Picker optgroups=${JSON.stringify(optgroupLabels)}, Neutral=${neutralOptions16}, Fuji=${fujiOptions16}, Ricoh=${ricohOptions16}, LUTs=${lutOptions16}`,
  );

  if (neutralOptions16 < 1) {
    failures.push('Picker must offer None (neutral)');
  }
  if (fujiOptions16 !== 5) {
    failures.push(`Picker must still offer exactly 5 Fujifilm camera looks, got ${fujiOptions16}`);
  }
  if (ricohOptions16 !== 7) {
    failures.push(`Picker must still offer exactly 7 Ricoh camera looks, got ${ricohOptions16}`);
  }
  if (lutOptions16 !== 2) {
    failures.push(`Picker must still offer 2 stubbed LUTs, got ${lutOptions16}`);
  }

  // -------------------------------------------------------------------------
  // 17. Grain select hidden for camera/LUT look, shown with Fine for film look; credit line shows (DV-4)
  // -------------------------------------------------------------------------
  console.log('17. Checking Grain select visibility and default, and credit line visibility...');
  const grainSelect = page.locator('[data-testid="grain-select"]');
  const filmCredit = page.locator('[data-testid="film-credit"]');

  // Select photo 1, assign a camera look
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.selectOption('[data-testid="look-select"]', 'builtin:fujifilm-classic-chrome');
  await page.waitForTimeout(100);

  if (await grainSelect.isVisible()) {
    failures.push('Grain select must be hidden when a camera look is selected');
  }
  if (await filmCredit.isVisible()) {
    failures.push('Film credit line must be hidden when a camera look is selected');
  }

  // Assign a film look
  await page.selectOption('[data-testid="look-select"]', 'film:kodak_portra_160');
  await page.waitForTimeout(100);

  if (!(await grainSelect.isVisible())) {
    failures.push('Grain select must be visible when a film look is selected');
  } else {
    const grainVal = await grainSelect.inputValue();
    if (grainVal !== 'fine') {
      failures.push(`Grain select default must be 'fine', got '${grainVal}'`);
    }
  }

  if (!(await filmCredit.isVisible())) {
    failures.push('Film credit line must be visible when a film look is selected');
  } else {
    const creditText = await filmCredit.innerText();
    if (!creditText.includes('Film simulation: spektrafilm (GPL-3.0) · film data CC BY-SA 4.0.')) {
      failures.push(`Film credit line text mismatch, got: "${creditText}"`);
    }
  }

  // -------------------------------------------------------------------------
  // 18. Changing grain disables Run until new dry run, and dry run carries grain (DV-4)
  // -------------------------------------------------------------------------
  console.log('18. Checking grain change invalidates dry run and dry run carries grain...');
  await page.locator('[data-testid="scope-all"]').click();
  await page.waitForTimeout(100);

  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });
  await page.waitForTimeout(100);

  if (await runBtn.isDisabled()) {
    failures.push('Run button should be enabled after dry run');
  }

  // Select photo 1 (which has film:kodak_portra_160)
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.waitForTimeout(100);

  // Change grain to standard
  await page.selectOption('[data-testid="grain-select"]', 'standard');
  await page.waitForTimeout(100);

  if (!(await runBtn.isDisabled())) {
    failures.push('Changing grain must disable Run button until a new dry run');
  }

  // New dry run
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });
  await page.waitForTimeout(100);

  if (await runBtn.isDisabled()) {
    failures.push('Run button should be enabled after new dry run');
  }

  const dryRunItems = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const photo1Planned = dryRunItems?.find((it) => it.name === 'DSCF0001.RAF');
  if (!photo1Planned || photo1Planned.grain !== 'standard') {
    failures.push(
      `Dry run items must carry the changed grain ('standard'), got: ${JSON.stringify(photo1Planned)}`,
    );
  }

  // -------------------------------------------------------------------------
  // 19. Changing grain sends preview request carrying look: "film:..." and grain (DV-4)
  // -------------------------------------------------------------------------
  console.log('19. Checking grain change triggers preview carrying film look and grain...');
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.previewRequests = [];
  });

  // Change grain from standard to off
  await page.selectOption('[data-testid="grain-select"]', 'off');
  await page.waitForTimeout(200);

  const grainPreviewReqs = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  console.log(`  Grain preview requests: ${JSON.stringify(grainPreviewReqs)}`);

  const lastGrainReq = grainPreviewReqs[grainPreviewReqs.length - 1];
  if (!lastGrainReq) {
    failures.push('Changing grain must trigger a preview request');
  } else {
    if (lastGrainReq.look !== 'film:kodak_portra_160') {
      failures.push(
        `Preview request must carry film look 'film:kodak_portra_160', got '${lastGrainReq.look}'`,
      );
    }
    if (lastGrainReq.grain !== 'off') {
      failures.push(`Preview request must carry grain 'off', got '${lastGrainReq.grain}'`);
    }
  }

  // -------------------------------------------------------------------------
  // 20. A new photograph's Noise reduction slider shows 25, and it is visible for a camera look and for a film look (DV-5)
  // -------------------------------------------------------------------------
  console.log('20. Checking Noise reduction slider shows 25 and is visible for camera look and film look...');
  const noiseSlider = page.locator('[data-testid="noise-slider"]');
  const noiseNumber = page.locator('[data-testid="noise-slider-number"]');

  // Select photo 2 and set Neutral (Rollchrome) so Rollchrome's NR default (25) is active
  await page.locator('.thumbnail-card[data-filename="DSCF0002.RAF"]').click();
  await page.getByRole('tab', { name: 'Look' }).click();
  await page.selectOption('[data-testid="look-select"]', 'neutral-rollchrome');
  await page.waitForTimeout(100);
  await page.getByRole('tab', { name: 'Light' }).click();

  if (!(await noiseSlider.isVisible())) {
    failures.push('Noise reduction slider must be visible');
  }
  const defaultVal = await noiseNumber.inputValue();
  if (defaultVal !== '25') {
    failures.push(`Noise reduction slider default must be 25, got '${defaultVal}'`);
  }

  // Camera look
  await page.getByRole('tab', { name: 'Look' }).click();
  await page.selectOption('[data-testid="look-select"]', 'builtin:fujifilm-classic-chrome');
  await page.waitForTimeout(100);
  await page.getByRole('tab', { name: 'Light' }).click();
  if (!(await noiseSlider.isVisible())) {
    failures.push('Noise reduction slider must be visible for a camera look');
  }

  // Film look
  await page.getByRole('tab', { name: 'Look' }).click();
  await page.selectOption('[data-testid="look-select"]', 'film:kodak_portra_160');
  await page.waitForTimeout(100);
  await page.getByRole('tab', { name: 'Light' }).click();
  if (!(await noiseSlider.isVisible())) {
    failures.push('Noise reduction slider must be visible for a film look');
  }

  // -------------------------------------------------------------------------
  // 21. Changing noise reduction disables Run until new dry run, and dry run carries noise_reduction (DV-5)
  // -------------------------------------------------------------------------
  console.log('21. Checking noise reduction change invalidates dry run and dry run carries noise_reduction...');
  await page.locator('[data-testid="scope-all"]').click();
  await page.waitForTimeout(100);

  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });
  await page.waitForTimeout(100);

  if (await runBtn.isDisabled()) {
    failures.push('Run button should be enabled after dry run');
  }

  // Select photo 1
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.waitForTimeout(100);

  // Change noise reduction to 50
  await noiseNumber.fill('50');
  await noiseNumber.dispatchEvent('change');
  await page.waitForTimeout(100);

  if (!(await runBtn.isDisabled())) {
    failures.push('Changing noise reduction must disable Run button until a new dry run');
  }

  // New dry run
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });
  await page.waitForTimeout(100);

  if (await runBtn.isDisabled()) {
    failures.push('Run button should be enabled after new dry run');
  }

  const dryRunItems21 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const photo1Planned21 = dryRunItems21?.find((it) => it.name === 'DSCF0001.RAF');
  if (!photo1Planned21 || photo1Planned21.noise_reduction !== 50) {
    failures.push(
      `Dry run items must carry the changed noise_reduction (50), got: ${JSON.stringify(photo1Planned21)}`,
    );
  }

  // -------------------------------------------------------------------------
  // 22. Changing noise reduction sends new preview request carrying noise_reduction (DV-5)
  // -------------------------------------------------------------------------
  console.log('22. Checking noise reduction change triggers preview carrying noise_reduction...');
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.previewRequests = [];
  });

  // Change noise reduction to 60
  await noiseNumber.fill('60');
  await noiseNumber.dispatchEvent('change');
  await page.waitForTimeout(200);

  const nrPreviewReqs = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  const lastNrReq = nrPreviewReqs[nrPreviewReqs.length - 1];
  if (!lastNrReq) {
    failures.push('Changing noise reduction must trigger a preview request');
  } else if (lastNrReq.noise_reduction !== 60) {
    failures.push(`Preview request must carry noise_reduction 60, got '${lastNrReq.noise_reduction}'`);
  }
  // -------------------------------------------------------------------------
  // 23. "None (neutral)" is developed as neutral; "Skip" leaves the photograph out (DV-7)
  // -------------------------------------------------------------------------
  console.log('23. Checking None (neutral) is sent as neutral and Skip as null...');
  await page.getByRole('tab', { name: 'Look' }).click();
  const lookSelect23 = page.locator('[data-testid="look-select"]');
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.waitForTimeout(100);
  await lookSelect23.selectOption('');
  await page.waitForTimeout(100);
  await dryRunBtn.click();
  await page.waitForSelector('[data-testid="review-section"]', { timeout: 3000 });
  await page.waitForTimeout(100);
  const items23 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const neutral23 = items23?.find((it) => it.name === 'DSCF0001.RAF');
  if (!neutral23 || neutral23.look !== 'neutral') {
    failures.push(`"None (neutral)" must be sent as look "neutral", got: ${JSON.stringify(neutral23)}`);
  }
  const noneLabel23 = await page
    .locator('.thumbnail-card[data-filename="DSCF0001.RAF"] .thumb-look')
    .textContent();
  if (noneLabel23?.trim() !== 'Neutral (Apple)') {
    failures.push(`An unassigned thumbnail must read "Neutral (Apple)", got "${noneLabel23}"`);
  }

  await lookSelect23.selectOption('skip');
  await page.waitForTimeout(100);
  if (!(await runBtn.isDisabled())) {
    failures.push('Choosing Skip must disable Run until a new dry run');
  }
  await dryRunBtn.click();
  await page.waitForTimeout(200);
  const items23b = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const skipped23 = items23b?.find((it) => it.name === 'DSCF0001.RAF');
  if (!skipped23 || skipped23.look !== null) {
    failures.push(`"Skip" must be sent as look null, got: ${JSON.stringify(skipped23)}`);
  }
  const skipLabel23 = await page
    .locator('.thumbnail-card[data-filename="DSCF0001.RAF"] .thumb-look')
    .textContent();
  if (skipLabel23?.trim() !== 'Skip') {
    failures.push(`A skipped thumbnail must read "Skip", got "${skipLabel23}"`);
  }

  // -------------------------------------------------------------------------
  // 24. Output settings lock Run and reach the dry run (DV-7)
  // -------------------------------------------------------------------------
  console.log('24. Checking JPEG + TIFF, long edge and output folder lock Run and reach the dry run...');
  await page.getByRole('tab', { name: 'Output' }).click();
  const outputSteps24 = [
    ['JPEG + TIFF', async () => page.locator('[data-testid="format-both"]').check()],
    ['long edge', async () => page.locator('[data-testid="long-edge-input"]').fill('2048')],
    [
      'output folder',
      async () =>
        page.locator('[data-testid="develop-output-folder"] input').first().fill('/photos/exports'),
    ],
  ];
  for (const [label, step] of outputSteps24) {
    await dryRunBtn.click();
    await page.waitForTimeout(150);
    await step();
    await page.waitForTimeout(100);
    if (!(await runBtn.isDisabled())) {
      failures.push(`Changing the ${label} must disable Run until a new dry run`);
    }
  }
  await dryRunBtn.click();
  await page.waitForTimeout(200);
  const output24 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanOutput);
  const format24 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanFormat);
  if (
    !output24 ||
    output24.also_tiff !== true ||
    output24.long_edge !== 2048 ||
    output24.folder !== '/photos/exports'
  ) {
    failures.push(
      `The dry run must carry output { also_tiff: true, long_edge: 2048, folder: "/photos/exports" }, got: ${JSON.stringify(output24)}`,
    );
  }
  if (format24?.kind !== 'jpeg') {
    failures.push(`JPEG + TIFF must send the JPEG format with also_tiff, got: ${JSON.stringify(format24)}`);
  }

  // -------------------------------------------------------------------------
  // 25. The destination note names the chosen folder (DV-7)
  // -------------------------------------------------------------------------
  console.log('25. Checking the destination note names the chosen output folder...');
  const note25 = await page.locator('[data-testid="destination-note"]').textContent();
  if (!note25?.includes('/photos/exports')) {
    failures.push(`The destination note must name the chosen folder, got "${note25}"`);
  }

  // -------------------------------------------------------------------------
  // 26. The running job shows time per photograph and time left (DV-8)
  // -------------------------------------------------------------------------
  console.log('26. Checking the running job shows time per photograph and time left...');
  if (await runBtn.isDisabled()) {
    await dryRunBtn.click();
    await page.waitForTimeout(200);
  }
  await runBtn.click();
  await page.waitForTimeout(150);
  // The stub reported 1 of 5 on watching; report 2 of 5 a moment later.
  await page.evaluate(() => {
    for (const listener of window.__DEVELOP_STUB__.activeJobListeners) {
      listener({
        id: 'timing',
        kind: 'develop',
        state: 'running',
        progress: 2,
        total: 5,
        message: 'Developing photo 3/5: DSCF0003.RAF',
        terminal: false,
      });
    }
  });
  await page.waitForTimeout(50);
  const timing26 = await page.locator('[data-testid="job-timing"]').first().textContent().catch(() => null);
  if (!timing26 || !/s per photograph · about .+ left/.test(timing26)) {
    failures.push(`A running job must show "… s per photograph · about … left", got "${timing26}"`);
  }

  // -------------------------------------------------------------------------
  // 27–29. Save as LUT (DV-6)
  // -------------------------------------------------------------------------
  console.log('27. Checking Save as LUT shows only for a film look, ticked for tungsten...');
  await page.waitForTimeout(700); // let the stub's job from check 26 finish
  await page.getByRole('tab', { name: 'Look' }).click();
  const lookSelect27 = page.locator('[data-testid="look-select"]');
  const saveLut = page.locator('[data-testid="save-lut"]');
  const lutNeutral = page.locator('[data-testid="lut-neutral"]');
  await page.locator('.thumbnail-card[data-filename="DSCF0002.RAF"]').click();
  await page.waitForTimeout(100);
  await lookSelect27.selectOption('builtin:ricoh-positive-film');
  await page.waitForTimeout(100);
  if ((await saveLut.count()) !== 0 || (await lutNeutral.count()) !== 0) {
    failures.push('Save as LUT and its checkbox must be hidden for a camera look');
  }
  await lookSelect27.selectOption('film:kodak_vision3_500t');
  await page.waitForTimeout(100);
  if ((await saveLut.count()) !== 1) {
    failures.push('Save as LUT must show for a film look');
  } else if (!(await lutNeutral.isChecked())) {
    failures.push('"Neutral grey (daylight)" must start ticked for Vision3 500T');
  }
  await lookSelect27.selectOption('film:kodak_portra_400');
  await page.waitForTimeout(100);
  if (await lutNeutral.isChecked()) {
    failures.push('"Neutral grey (daylight)" must start unticked for Portra 400');
  }

  console.log('28. Checking saving calls saveFilmLut and shows the path...');
  console.log('29. Checking saving a LUT leaves Run enabled...');
  await dryRunBtn.click();
  await page.waitForTimeout(200);
  const runEnabledBefore = !(await runBtn.isDisabled());
  await saveLut.click();
  await page.waitForTimeout(200);
  const calls28 = await page.evaluate(() => window.__DEVELOP_STUB__.saveLutCalls);
  const planFolder28 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanFolder);
  const call28 = calls28[calls28.length - 1];
  if (
    !call28 ||
    call28.stock !== 'kodak_portra_400' ||
    call28.balance !== 'asfilm' ||
    call28.folder !== planFolder28
  ) {
    failures.push(
      `saveFilmLut must get the folder, kodak_portra_400 and asfilm, got ${JSON.stringify(call28)} (folder ${planFolder28})`,
    );
  }
  const path28 = await page.locator('[data-testid="lut-path"]').textContent().catch(() => null);
  if (!path28?.includes('Stub LUT (spektrafilm).cube')) {
    failures.push(`The saved LUT's path must be shown, got "${path28}"`);
  }
  if (!runEnabledBefore) {
    failures.push('Run should be enabled after the dry run in check 29');
  } else if (await runBtn.isDisabled()) {
    failures.push('Saving a LUT must leave Run enabled');
  }

  // -------------------------------------------------------------------------
  // 30. Lens correction (DV-9)
  // -------------------------------------------------------------------------
  console.log('30. Checking lens correction defaults on, reaches dry run and preview, and locks Run...');
  await page.getByRole('tab', { name: 'Light' }).click();
  const lensBox = page.locator('[data-testid="lens-correction"]');
  await page.locator('.thumbnail-card[data-filename="DSCF0004.RAF"]').click();
  await page.waitForTimeout(150);
  if (!(await lensBox.isChecked())) {
    failures.push('Lens correction must be on for a new photograph');
  }
  await dryRunBtn.click();
  await page.waitForTimeout(200);
  const items30 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const item30 = items30?.find((it) => it.name === 'DSCF0004.RAF');
  if (!item30 || item30.lens_correction !== true) {
    failures.push(`The dry run must carry lens_correction: true, got ${JSON.stringify(item30)}`);
  }
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.previewRequests = [];
  });
  await lensBox.uncheck();
  await page.waitForTimeout(250);
  if (!(await runBtn.isDisabled())) {
    failures.push('Turning lens correction off must disable Run until a new dry run');
  }
  const previews30 = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  const last30 = previews30[previews30.length - 1];
  if (!last30 || last30.lens_correction !== false) {
    failures.push(`The preview must follow the checkbox, got ${JSON.stringify(last30)}`);
  }
  await dryRunBtn.click();
  await page.waitForTimeout(200);
  const items30b = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const item30b = items30b?.find((it) => it.name === 'DSCF0004.RAF');
  if (!item30b || item30b.lens_correction !== false) {
    failures.push(`The dry run must carry lens_correction: false after unticking, got ${JSON.stringify(item30b)}`);
  }

  // -------------------------------------------------------------------------
  // 31. Capture sharpening (DV-10)
  // -------------------------------------------------------------------------
  console.log('31. Checking capture sharpening defaults to 50, reaches the dry run, and locks Run...');
  const sharpenNumber = page.locator('[data-testid="sharpen-slider-number"]');
  await page.locator('.thumbnail-card[data-filename="DSCF0005.RAF"]').click();
  await page.getByRole('tab', { name: 'Look' }).click();
  await page.selectOption('[data-testid="look-select"]', 'neutral-rollchrome');
  await page.waitForTimeout(150);
  await page.getByRole('tab', { name: 'Light' }).click();
  const shown31 = await sharpenNumber.inputValue().catch(() => null);
  if (Number(shown31) !== 50) {
    failures.push(`Capture sharpening must show 50 for a new photograph, got "${shown31}"`);
  }
  await dryRunBtn.click();
  await page.waitForTimeout(200);
  await sharpenNumber.fill('80');
  await sharpenNumber.dispatchEvent('change');
  await page.waitForTimeout(150);
  if (!(await runBtn.isDisabled())) {
    failures.push('Changing capture sharpening must disable Run until a new dry run');
  }
  await dryRunBtn.click();
  await page.waitForTimeout(200);
  const items31 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const item31 = items31?.find((it) => it.name === 'DSCF0005.RAF');
  if (!item31 || item31.capture_sharpening !== 80) {
    failures.push(`The dry run must carry capture_sharpening 80, got ${JSON.stringify(item31)}`);
  }

  // -------------------------------------------------------------------------
  // 32. The preview uses the window (DV-17)
  // -------------------------------------------------------------------------
  console.log('32. Checking preview uses the window at 1280x900 and 1920x1080...');
  const previewDisplay32 = page.locator('[data-testid="preview-container"] .preview-display');
  const box1280 = await previewDisplay32.boundingBox();
  if (!box1280 || box1280.width < 520 || box1280.height < 520) {
    failures.push(
      `Preview display at 1280x900 must be at least 520x520, got ${box1280?.width}x${box1280?.height}`,
    );
  }

  // Set viewport to 1920x1080 and re-measure
  await page.setViewportSize({ width: 1920, height: 1080 });
  await page.waitForTimeout(200);

  const box1920 = await previewDisplay32.boundingBox();
  if (!box1920 || box1920.width < 1150 || box1920.height < 700) {
    failures.push(
      `Preview display at 1920x1080 must be at least 1150x700, got ${box1920?.width}x${box1920?.height}`,
    );
  }
  const screenshotPath1920 = join(OUT, 'develop-1920.png');
  await page.screenshot({ path: screenshotPath1920, fullPage: true });
  console.log(`Wrote layout screenshot proof to ${screenshotPath1920}`);

  // Check 1024x768 stacked layout (below 1100px) without horizontal overflow
  await page.setViewportSize({ width: 1024, height: 768 });
  await page.waitForTimeout(200);
  const overflow1024 = await page.evaluate(
    () => document.documentElement.scrollWidth > document.documentElement.clientWidth,
  );
  if (overflow1024) {
    failures.push('At 1024x768 the page must not overflow horizontally');
  }
  const screenshotPath1024 = join(OUT, 'develop-1024.png');
  await page.screenshot({ path: screenshotPath1024, fullPage: true });
  console.log(`Wrote layout screenshot proof to ${screenshotPath1024}`);

  // Set viewport back to 1280x900 afterwards
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.waitForTimeout(200);

  const previewNatWidth32 = await page.evaluate(() => {
    const img = document.querySelector('[data-testid="preview-image"]');
    return img ? img.naturalWidth : 0;
  });
  if (previewNatWidth32 <= 0) {
    failures.push(`Preview image naturalWidth must be > 0, got ${previewNatWidth32}`);
  }

  const screenshotPath1280 = join(OUT, 'develop.png');
  await page.screenshot({ path: screenshotPath1280, fullPage: true });
  console.log(`Wrote layout screenshot proof to ${screenshotPath1280}`);

  // -------------------------------------------------------------------------
  // 33. The filmstrip and the settings divider (UI-7)
  // -------------------------------------------------------------------------
  console.log('33. Checking filmstrip alignment, keyboard navigation, and settings divider...');
  const filmstrip33 = page.locator('[role="listbox"][aria-label="Photographs"]');
  const cards33 = filmstrip33.locator('.thumbnail-card');
  const cardCount = await cards33.count();
  if (cardCount !== 6) {
    failures.push(`Expected 6 cards in filmstrip, got ${cardCount}`);
  } else {
    const tops = [];
    for (let i = 0; i < cardCount; i++) {
      const box = await cards33.nth(i).boundingBox();
      if (box) tops.push(box.y);
    }
    if (tops.length !== 6) {
      failures.push('Could not obtain bounding box for all 6 filmstrip cards');
    } else {
      const firstTop = tops[0];
      for (let i = 1; i < tops.length; i++) {
        if (Math.abs(tops[i] - firstTop) > 1) {
          failures.push(`All six cards must share the same top (±1): card 0 has top ${firstTop}, card ${i} has top ${tops[i]}`);
        }
      }
    }
  }

  // Select first card to establish known state
  await cards33.first().dispatchEvent('click');
  await page.waitForTimeout(100);

  // Clear recorded preview requests
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.previewRequests = [];
  });

  // With focus in the strip, ArrowRight makes the next card is-last-clicked, and next preview request names that photograph
  await filmstrip33.focus();
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(150);

  const card2 = filmstrip33.locator('.thumbnail-card:nth-child(2)');
  const card2Last = await card2.evaluate((el) => el.classList.contains('is-last-clicked'));
  if (!card2Last) {
    failures.push('ArrowRight with focus in strip must make the next card is-last-clicked');
  }

  const reqsAfterRight = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  const lastReq33 = reqsAfterRight[reqsAfterRight.length - 1];
  const card2Name = await card2.getAttribute('data-filename');
  if (!lastReq33 || lastReq33.name !== card2Name) {
    failures.push(`Next preview request must name ${card2Name}, got '${lastReq33?.name}'`);
  }

  // Shift+ArrowRight adds the next card to the selection
  await page.keyboard.press('Shift+ArrowRight');
  await page.waitForTimeout(150);

  const card3 = filmstrip33.locator('.thumbnail-card:nth-child(3)');
  const card2Selected = await card2.evaluate((el) => el.classList.contains('active'));
  const card3Selected = await card3.evaluate((el) => el.classList.contains('active'));
  const card3Last = await card3.evaluate((el) => el.classList.contains('is-last-clicked'));
  if (!card2Selected || !card3Selected) {
    failures.push('Shift+ArrowRight must add the next card to the selection (keeping previous selection)');
  }
  if (!card3Last) {
    failures.push('Shift+ArrowRight must make the newly selected card is-last-clicked');
  }

  // Dragging develop-settings-divider by -2000 and +2000 clamps settings column to 560 and 320 (±1)
  const divider33 = page.locator('[data-testid="develop-settings-divider"]');
  const settingsCol33 = page.locator('.controls-panel');
  const dividerBox = await divider33.boundingBox();

  if (!dividerBox) {
    failures.push('Missing bounding box for develop-settings-divider');
  } else {
    const startX = dividerBox.x + dividerBox.width / 2;
    const startY = dividerBox.y + dividerBox.height / 2;

    // Drag by -2000
    await page.mouse.move(startX, startY);
    await page.mouse.down();
    await page.mouse.move(startX - 2000, startY, { steps: 5 });
    await page.mouse.up();
    await page.waitForTimeout(100);

    const settingsBoxLeft = await settingsCol33.boundingBox();
    if (!settingsBoxLeft || Math.abs(settingsBoxLeft.width - 560) > 1) {
      failures.push(`Settings column must clamp to 560 ± 1 px when dragged by -2000, got ${settingsBoxLeft?.width}px`);
    }

    // Drag by +2000
    const dividerBox2 = await divider33.boundingBox();
    const startX2 = (dividerBox2?.x ?? startX) + (dividerBox2?.width ?? 12) / 2;
    const startY2 = (dividerBox2?.y ?? startY) + (dividerBox2?.height ?? 100) / 2;

    await page.mouse.move(startX2, startY2);
    await page.mouse.down();
    await page.mouse.move(startX2 + 2000, startY2, { steps: 5 });
    await page.mouse.up();
    await page.waitForTimeout(100);

    const settingsBoxRight = await settingsCol33.boundingBox();
    if (!settingsBoxRight || Math.abs(settingsBoxRight.width - 320) > 1) {
      failures.push(`Settings column must clamp to 320 ± 1 px when dragged by +2000, got ${settingsBoxRight?.width}px`);
    }

    // Reload keeps the last width (320 ± 1)
    await page.reload({ waitUntil: 'networkidle' });
    await page.waitForTimeout(200);

    const folderInput33 = page.locator('input[placeholder="/path/to/raw/photos"]');
    await folderInput33.fill('/Volumes/Photos/RAW');
    await folderInput33.press('Enter');
    await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 3000 });
    await page.waitForTimeout(300);

    const settingsBoxReloaded = await page.locator('.controls-panel').boundingBox();
    if (!settingsBoxReloaded || Math.abs(settingsBoxReloaded.width - 320) > 1) {
      failures.push(`Settings column must remember 320 ± 1 px across reload, got ${settingsBoxReloaded?.width}px`);
    }

    // Clear rollchrome.develop.settingsWidth at the end
    await page.evaluate(() => localStorage.removeItem('rollchrome.develop.settingsWidth'));
  }

  // -------------------------------------------------------------------------
  // 34. Enlarge (DV-17)
  // -------------------------------------------------------------------------
  console.log('34. Checking enlarge overlay, Escape, and Close button...');
  // Ensure preview is loaded for a selected photograph
  const enlargeBtn = page.locator('[data-testid="preview-enlarge"]');
  if (!(await enlargeBtn.isVisible())) {
    await page.locator('.thumbnail-card:nth-child(1)').click();
    await page.waitForSelector('[data-testid="preview-image"]', { timeout: 3000 });
    await page.waitForTimeout(200);
  }

  await enlargeBtn.click();
  await page.waitForTimeout(150);

  const overlay34 = page.locator('[data-testid="preview-overlay"]');
  if (!(await overlay34.isVisible())) {
    failures.push('preview-overlay must be visible after clicking preview-enlarge');
  }

  const overlayBox = await overlay34.boundingBox();
  const vp34 = page.viewportSize();
  if (
    !overlayBox ||
    !vp34 ||
    Math.abs(overlayBox.width - vp34.width) > 1 ||
    Math.abs(overlayBox.height - vp34.height) > 1 ||
    Math.abs(overlayBox.x) > 1 ||
    Math.abs(overlayBox.y) > 1
  ) {
    failures.push(
      `preview-overlay bounding box must match viewport (${vp34?.width}x${vp34?.height}), got ${JSON.stringify(overlayBox)}`,
    );
  }

  const overlayImgNaturalWidth = await page.evaluate(() => {
    const img = document.querySelector('[data-testid="preview-overlay"] img');
    return img ? img.naturalWidth : 0;
  });
  if (overlayImgNaturalWidth <= 0) {
    failures.push(`Overlay preview image must have naturalWidth > 0, got ${overlayImgNaturalWidth}`);
  }

  // Press Escape: the overlay is gone
  await page.keyboard.press('Escape');
  await page.waitForTimeout(150);
  if (await overlay34.isVisible()) {
    failures.push('preview-overlay must close when Escape is pressed');
  }

  // Open it again and click Close: it is gone
  await enlargeBtn.click();
  await page.waitForTimeout(150);
  if (!(await overlay34.isVisible())) {
    failures.push('preview-overlay must be visible after clicking preview-enlarge again');
  }

  const closeBtn34 = page.locator('[data-testid="preview-overlay"] button');
  await closeBtn34.click();
  await page.waitForTimeout(150);
  if (await overlay34.isVisible()) {
    failures.push('preview-overlay must close when Close button is clicked');
  }

  // -------------------------------------------------------------------------
  // 35. Apple neutral vs Rollchrome neutral & Apple slider defaults (AR-2)
  // -------------------------------------------------------------------------
  console.log('35. Checking Apple vs Rollchrome neutral picker and Apple slider defaults...');
  await page.reload({ waitUntil: 'networkidle' });
  await page.waitForTimeout(200);
  const folderInput35 = page.locator('input[placeholder="/path/to/raw/photos"]');
  await folderInput35.fill('/Volumes/Photos/RAW');
  await folderInput35.press('Enter');
  await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 3000 });
  await page.locator('.thumbnail-card:nth-child(1)').click();
  await page.waitForTimeout(250);

  const neutralOptionTexts35 = await page
    .locator('[data-testid="look-select"] optgroup[label="Neutral"] option')
    .allTextContents();
  if (
    !neutralOptionTexts35.some((t) => t.includes('Neutral (Apple)')) ||
    !neutralOptionTexts35.some((t) => t.includes('Neutral (Rollchrome)'))
  ) {
    failures.push(`Neutral optgroup must offer Neutral (Apple) and Neutral (Rollchrome), got ${JSON.stringify(neutralOptionTexts35)}`);
  }
  const initialLookVal35 = await page.locator('[data-testid="look-select"]').inputValue();
  if (initialLookVal35 !== '') {
    failures.push(`Apple neutral must be selected by default, got ${JSON.stringify(initialLookVal35)}`);
  }

  await page.getByRole('tab', { name: 'Light' }).click();
  const nrTag35 = await page.locator('[data-testid="noise-slider-tag"]').textContent();
  const sharpTag35 = await page.locator('[data-testid="sharpen-slider-tag"]').textContent();
  if (nrTag35?.trim() !== 'Apple' || sharpTag35?.trim() !== 'Apple') {
    failures.push(`Sliders on Apple neutral must show "Apple" tag, got ${JSON.stringify([nrTag35, sharpTag35])}`);
  }

  const appleNrInit = await page.locator('[data-testid="noise-slider-slider"]').inputValue();
  const appleSharpInit = await page.locator('[data-testid="sharpen-slider-slider"]').inputValue();
  if (appleNrInit !== '50' || appleSharpInit !== '40') {
    failures.push(`Apple neutral sliders must show stub defaults (50, 40), got (${appleNrInit}, ${appleSharpInit})`);
  }

  // Screenshot of the picker and sliders on Apple's neutral
  await page.locator('.controls-panel').evaluate((el) => {
    el.scrollTop = 0;
  });
  await page.waitForTimeout(100);
  await page.screenshot({ path: join(OUT, 'develop-apple-neutral.png'), fullPage: false });

  // Dry run before moving sliders must send null for apple_noise_reduction / apple_sharpness
  await dryRunBtn.click();
  await page.waitForTimeout(150);
  const planInit35 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const itemInit35 = planInit35?.find((it) => it.name === 'DSCF0001.RAF');
  if (
    !itemInit35 ||
    itemInit35.look !== 'neutral' ||
    itemInit35.apple_noise_reduction !== null ||
    itemInit35.apple_sharpness !== null
  ) {
    failures.push(`Untouched Apple neutral must send look="neutral" and null apple sliders, got ${JSON.stringify(itemInit35)}`);
  }

  // Move both sliders -> preview and dry run carry the moved values
  const nrNum35 = page.locator('[data-testid="noise-slider-number"]');
  await nrNum35.fill('70');
  await nrNum35.dispatchEvent('change');
  const sharpNum35 = page.locator('[data-testid="sharpen-slider-number"]');
  await sharpNum35.fill('85');
  await sharpNum35.dispatchEvent('change');
  await page.waitForTimeout(200);

  const previewReqs35 = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  const lastPreview35 = previewReqs35[previewReqs35.length - 1];
  if (
    !lastPreview35 ||
    lastPreview35.apple_noise_reduction !== 70 ||
    lastPreview35.apple_sharpness !== 85
  ) {
    failures.push(`Preview on Apple neutral must carry moved slider values (70, 85), got ${JSON.stringify(lastPreview35)}`);
  }

  await dryRunBtn.click();
  await page.waitForTimeout(150);
  const planMoved35 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const itemMoved35 = planMoved35?.find((it) => it.name === 'DSCF0001.RAF');
  if (
    !itemMoved35 ||
    itemMoved35.apple_noise_reduction !== 70 ||
    itemMoved35.apple_sharpness !== 85
  ) {
    failures.push(`Moved Apple neutral sliders must reach dry run (70, 85), got ${JSON.stringify(itemMoved35)}`);
  }

  // Switch to Neutral (Rollchrome) -> tags disappear, Rollchrome defaults (25, 50) appear
  await page.getByRole('tab', { name: 'Look' }).click();
  await page.locator('[data-testid="look-select"]').selectOption('neutral-rollchrome');
  await page.waitForTimeout(200);
  await page.getByRole('tab', { name: 'Light' }).click();
  if (
    (await page.locator('[data-testid="noise-slider-tag"]').count()) !== 0 ||
    (await page.locator('[data-testid="sharpen-slider-tag"]').count()) !== 0
  ) {
    failures.push('Sliders on Neutral (Rollchrome) must not show Apple tag');
  }
  const rcNrVal = await page.locator('[data-testid="noise-slider-slider"]').inputValue();
  const rcSharpVal = await page.locator('[data-testid="sharpen-slider-slider"]').inputValue();
  if (rcNrVal !== '25' || rcSharpVal !== '50') {
    failures.push(`Rollchrome neutral sliders must show defaults (25, 50), got (${rcNrVal}, ${rcSharpVal})`);
  }
  await dryRunBtn.click();
  await page.waitForTimeout(150);
  const planRc35 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const itemRc35 = planRc35?.find((it) => it.name === 'DSCF0001.RAF');
  if (
    !itemRc35 ||
    itemRc35.look !== 'neutral-rollchrome' ||
    itemRc35.noise_reduction !== 25 ||
    itemRc35.capture_sharpening !== 50
  ) {
    failures.push(`Neutral (Rollchrome) must send look="neutral-rollchrome" and (25, 50), got ${JSON.stringify(itemRc35)}`);
  }

  // -------------------------------------------------------------------------
  // 36. Filmstrip caption for neutral looks (AR-3)
  // -------------------------------------------------------------------------
  console.log('36. Checking unassigned photograph filmstrip caption reads Neutral (Apple)...');
  const unassignedCard36 = await page
    .locator('.thumbnail-card[data-filename="DSCF0002.RAF"] .thumb-look')
    .textContent();
  if (unassignedCard36?.trim() !== 'Neutral (Apple)') {
    failures.push(`Unassigned photograph filmstrip caption must read "Neutral (Apple)", got "${unassignedCard36}"`);
  }
  const rcCard36 = await page
    .locator('.thumbnail-card[data-filename="DSCF0001.RAF"] .thumb-look')
    .textContent();
  if (rcCard36?.trim() !== 'Neutral (Rollchrome)') {
    failures.push(`Rollchrome neutral filmstrip caption must read "Neutral (Rollchrome)", got "${rcCard36}"`);
  }

  // -------------------------------------------------------------------------
  // 37. Light group order, initial as-shot temperature, and track marker (QL-2)
  // -------------------------------------------------------------------------
  console.log('37. Checking Light group order, initial as-shot temperature, and track marker...');
  const lightGroup = page.locator('#develop-tab-light-panel');
  if (!(await lightGroup.isVisible())) {
    failures.push('Light group must be visible');
  } else {
    const sliderOrder = await lightGroup
      .locator('[data-testid$="-slider"]')
      .evaluateAll((els) =>
        els
          .map((el) => el.getAttribute('data-testid'))
          .filter((id) => id && !id.endsWith('-slider-slider')),
      );
    // Input elements have data-testid="<id>-slider"; check their exact order
    const inputOrder = await lightGroup
      .locator('[data-testid="section-white-balance"] input[type="range"], [data-testid="section-tone"] input[type="range"]')
      .evaluateAll((els) => els.map((el) => el.getAttribute('data-testid')));
    const expectedOrder = [
      'temperature-slider-slider',
      'tint-slider-slider',
      'contrast-slider-slider',
      'highlights-slider-slider',
      'shadows-slider-slider',
    ];
    if (JSON.stringify(inputOrder) !== JSON.stringify(expectedOrder)) {
      failures.push(`Light group slider order mismatch: expected ${JSON.stringify(expectedOrder)}, got ${JSON.stringify(inputOrder)} (all=${JSON.stringify(sliderOrder)})`);
    }
    const markerVisible = await page.locator('[data-testid="temperature-slider-marker"]').isVisible();
    if (!markerVisible) {
      failures.push('Temperature slider must show as-shot marker on track');
    }
    const initTemp = await page.locator('[data-testid="temperature-slider-slider"]').inputValue();
    if (initTemp !== '5600') {
      failures.push(`Initial Temperature on Rollchrome neutral must be as-shot 5600, got ${initTemp}`);
    }
  }

  // -------------------------------------------------------------------------
  // 38. Light controls trigger preview requests and reach dry run (QL-2)
  // -------------------------------------------------------------------------
  console.log('38. Checking Light controls trigger preview requests and reach dry run...');
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.previewRequests = [];
  });
  const setSlider = async (testId, val) => {
    const num = page.locator(`[data-testid="${testId}-number"]`);
    await num.fill(String(val));
    await num.dispatchEvent('change');
    await page.waitForTimeout(100);
  };
  await setSlider('temperature-slider', 6500);
  await setSlider('tint-slider', 25);
  await setSlider('contrast-slider', -30);
  await setSlider('highlights-slider', -40);
  await setSlider('shadows-slider', 35);

  const lightPreviewReqs = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  const lastLightReq = lightPreviewReqs[lightPreviewReqs.length - 1];
  if (
    !lastLightReq ||
    lastLightReq.temperature !== 6500 ||
    lastLightReq.tint !== 25 ||
    lastLightReq.contrast !== -30 ||
    lastLightReq.highlights !== -40 ||
    lastLightReq.shadows !== 35
  ) {
    failures.push(`Light preview request mismatch: ${JSON.stringify(lastLightReq)}`);
  }

  await dryRunBtn.click();
  await page.waitForTimeout(150);
  const planLight38 = await page.evaluate(() => window.__DEVELOP_STUB__.lastPlanItems);
  const itemLight38 = planLight38?.find((it) => it.name === 'DSCF0001.RAF');
  if (
    !itemLight38 ||
    itemLight38.temperature !== 6500 ||
    itemLight38.tint !== 25 ||
    itemLight38.contrast !== -30 ||
    itemLight38.highlights !== -40 ||
    itemLight38.shadows !== 35
  ) {
    failures.push(`Light dry run item mismatch: ${JSON.stringify(itemLight38)}`);
  }

  // -------------------------------------------------------------------------
  // 39. Double-click resets Temperature to as-shot and Tint to 0 (QL-2)
  // -------------------------------------------------------------------------
  console.log('39. Checking double-click resets Temperature to as-shot and Tint to 0...');
  await page.locator('[data-testid="temperature-slider-label"]').dblclick();
  await page.waitForTimeout(100);
  await page.locator('[data-testid="tint-slider-label"]').dblclick();
  await page.waitForTimeout(100);
  const resetTemp = await page.locator('[data-testid="temperature-slider-slider"]').inputValue();
  const resetTint = await page.locator('[data-testid="tint-slider-slider"]').inputValue();
  if (resetTemp !== '5600' || resetTint !== '0') {
    failures.push(`Double-click reset expected (5600, 0), got (${resetTemp}, ${resetTint})`);
  }

  // -------------------------------------------------------------------------
  // 40. Mixed selection shows "mixed" tag on Light sliders (QL-2)
  // -------------------------------------------------------------------------
  console.log('40. Checking mixed selection shows "mixed" tag on Light sliders...');
  await page.locator('.thumbnail-card[data-filename="DSCF0002.RAF"]').click({ modifiers: ['Shift'] });
  await page.waitForTimeout(150);
  const mixedTag = page.locator('[data-testid="contrast-slider-tag"]');
  if (!(await mixedTag.isVisible()) || (await mixedTag.innerText()).trim().toLowerCase() !== 'mixed') {
    failures.push(`Mixed selection must show "mixed" tag on Contrast, got visible=${await mixedTag.isVisible()}`);
  }

  // -------------------------------------------------------------------------
  // 41. Apple neutral limits Highlights to -100..0 and clamps stored positive (QL-2)
  // -------------------------------------------------------------------------
  console.log('41. Checking Apple neutral limits Highlights to -100..0 and clamps positive values...');
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.waitForTimeout(100);
  await page.getByRole('tab', { name: 'Look' }).click();
  await page.locator('[data-testid="look-select"]').selectOption('neutral-rollchrome');
  await page.waitForTimeout(100);
  await page.getByRole('tab', { name: 'Light' }).click();
  await setSlider('highlights-slider', 50);
  await page.getByRole('tab', { name: 'Look' }).click();
  await page.locator('[data-testid="look-select"]').selectOption('');
  await page.waitForTimeout(150);
  await page.getByRole('tab', { name: 'Light' }).click();

  const appleHlMax = await page.locator('[data-testid="highlights-slider-slider"]').getAttribute('max');
  const appleHlTitle = await page.locator('[data-testid="highlights-slider-slider"]').getAttribute('title');
  const appleHlVal = await page.locator('[data-testid="highlights-slider-slider"]').inputValue();
  if (appleHlMax !== '0') {
    failures.push(`Apple neutral Highlights max must be "0", got "${appleHlMax}"`);
  }
  if (appleHlTitle !== "Apple's engine can only recover highlights") {
    failures.push(`Apple neutral Highlights title mismatch, got "${appleHlTitle}"`);
  }
  if (appleHlVal !== '0') {
    failures.push(`Apple neutral must clamp stored positive Highlights (50) to 0, got "${appleHlVal}"`);
  }

  // -------------------------------------------------------------------------
  // 42. 85B daylight filter checkbox absent on Portra 400, present on Vision3 500T (QL-1c)
  // -------------------------------------------------------------------------
  console.log('42. Checking 85B filter checkbox visibility on Portra 400 vs Vision3 500T...');
  await page.getByRole('tab', { name: 'Look' }).click();
  const daylightFilter = page.locator('[data-testid="daylight-filter"]');
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.waitForTimeout(100);
  await page.locator('[data-testid="look-select"]').selectOption('film:kodak_portra_400');
  await page.waitForTimeout(100);
  if (await daylightFilter.count() !== 0) {
    failures.push('85B filter checkbox must be absent on Portra 400');
  }
  await page.locator('[data-testid="look-select"]').selectOption('film:kodak_vision3_500t');
  await page.waitForTimeout(100);
  if (!(await daylightFilter.isVisible())) {
    failures.push('85B filter checkbox must be visible on Vision3 500T');
  }
  if (await daylightFilter.isChecked()) {
    failures.push('85B filter checkbox must default to unchecked on Vision3 500T');
  }
  const dfTitle = await daylightFilter.getAttribute('title');
  if (dfTitle !== 'Tungsten film is blue in daylight. An 85B on the lens balances it.') {
    failures.push(`85B filter title mismatch: got "${dfTitle}"`);
  }

  // -------------------------------------------------------------------------
  // 43. Ticking 85B filter sends daylight_filter: true in preview request and dry run (QL-1c)
  // -------------------------------------------------------------------------
  console.log('43. Checking ticking 85B filter sends daylight_filter: true in preview request...');
  await page.evaluate(() => {
    window.__DEVELOP_STUB__.previewRequests = [];
  });
  await daylightFilter.check();
  await page.waitForTimeout(150);
  const dfPreviewReqs = await page.evaluate(() => window.__DEVELOP_STUB__.previewRequests);
  const lastDfReq = dfPreviewReqs[dfPreviewReqs.length - 1];
  if (!lastDfReq || lastDfReq.daylight_filter !== true) {
    failures.push(`Ticking 85B filter must send daylight_filter: true in preview request, got: ${JSON.stringify(lastDfReq)}`);
  }

  // -------------------------------------------------------------------------
  // 44. Mixed selection on tungsten photos shows mixed state on 85B filter (QL-1c)
  // -------------------------------------------------------------------------
  console.log('44. Checking mixed selection shows mixed on 85B filter...');
  await page.locator('.thumbnail-card[data-filename="DSCF0002.RAF"]').click();
  await page.waitForTimeout(100);
  await page.locator('[data-testid="look-select"]').selectOption('film:kodak_vision3_500t');
  await page.waitForTimeout(100);
  // DSCF0001 has daylight_filter=true, DSCF0002 has daylight_filter=false
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click({ modifiers: ['Meta'] });
  await page.waitForTimeout(150);
  const dfIndeterminate = await daylightFilter.evaluate((el) => el.indeterminate);
  const dfMixedVisible = await page.locator('[data-testid="daylight-filter-mixed"]').isVisible();
  if (!dfIndeterminate || !dfMixedVisible) {
    failures.push(`Mixed 85B filter selection must show indeterminate and mixed indicator (indeterminate=${dfIndeterminate}, mixedVisible=${dfMixedVisible})`);
  }

  // -------------------------------------------------------------------------
  // 45. Inspector tab list, aria-selected, ArrowRight, and panel visibility (QL-3b)
  // -------------------------------------------------------------------------
  console.log('45. Checking inspector tab list, aria-selected, ArrowRight, and panel visibility...');
  await page.reload({ waitUntil: 'networkidle' });
  await page.waitForTimeout(200);
  const folderInput45 = page.locator('input[placeholder="/path/to/raw/photos"]');
  await folderInput45.fill('/Volumes/Photos/RAW');
  await folderInput45.press('Enter');
  await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 3000 });
  await page.waitForTimeout(200);

  const tablist = page.locator('.controls-panel [role="tablist"]');
  const tabs45 = tablist.locator('[role="tab"]');
  const tabLabels = await tabs45.allTextContents();
  if (JSON.stringify(tabLabels.map((t) => t.trim())) !== JSON.stringify(['Look', 'Light', 'Output'])) {
    failures.push(`Inspector tab list must be Look, Light, Output; got ${JSON.stringify(tabLabels)}`);
  }

  const panelIds = {
    Look: '#develop-tab-look-panel',
    Light: '#develop-tab-light-panel',
    Output: '#develop-tab-output-panel',
  };
  const assertActiveTabAndPanels = async (activeName) => {
    for (const name of ['Look', 'Light', 'Output']) {
      const tab = tablist.getByRole('tab', { name });
      const selected = await tab.getAttribute('aria-selected');
      const expected = name === activeName ? 'true' : 'false';
      if (selected !== expected) {
        failures.push(`Tab "${name}" aria-selected expected "${expected}", got "${selected}" when "${activeName}" is active`);
      }
      const panelVisible = await page.locator(panelIds[name]).isVisible();
      if (name === activeName && !panelVisible) {
        failures.push(`Panel for "${name}" must be visible when active`);
      }
      if (name !== activeName && panelVisible) {
        failures.push(`Panel for "${name}" must be hidden when "${activeName}" is active`);
      }
    }
  };

  await assertActiveTabAndPanels('Look');
  await tablist.getByRole('tab', { name: 'Light' }).click();
  await page.waitForTimeout(50);
  await assertActiveTabAndPanels('Light');
  await tablist.getByRole('tab', { name: 'Output' }).click();
  await page.waitForTimeout(50);
  await assertActiveTabAndPanels('Output');

  // ArrowRight from Look moves to Light and shows its panel
  await tablist.getByRole('tab', { name: 'Look' }).click();
  await tablist.getByRole('tab', { name: 'Look' }).focus();
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(50);
  await assertActiveTabAndPanels('Light');

  // -------------------------------------------------------------------------
  // 46. Film card: look name, tungsten lines, and mixed looks (QL-3b)
  // -------------------------------------------------------------------------
  console.log('46. Checking film card look name, tungsten lines, and mixed looks...');
  await tablist.getByRole('tab', { name: 'Look' }).click();
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.locator('[data-testid="look-select"]').selectOption('film:kodak_portra_400');
  await page.waitForTimeout(100);
  const filmCard = page.locator('[data-testid="film-card"]');
  const portraText = await filmCard.innerText();
  if (!portraText.includes('Kodak Portra 400')) {
    failures.push(`Film card must show selected look name "Kodak Portra 400", got "${portraText}"`);
  }

  await page.locator('[data-testid="look-select"]').selectOption('film:kodak_vision3_500t');
  await page.waitForTimeout(100);
  const tungstenOffText = await filmCard.innerText();
  if (!tungstenOffText.includes('Tungsten · blue in daylight')) {
    failures.push(`Tungsten stock with 85B off must show "Tungsten · blue in daylight", got "${tungstenOffText}"`);
  }
  await page.locator('[data-testid="daylight-filter"]').check();
  await page.waitForTimeout(100);
  const tungstenOnText = await filmCard.innerText();
  if (!tungstenOnText.includes('Tungsten · 85B filter on')) {
    failures.push(`Tungsten stock with 85B on must show "Tungsten · 85B filter on", got "${tungstenOnText}"`);
  }

  // Mixed looks
  await page.locator('.thumbnail-card[data-filename="DSCF0002.RAF"]').click({ modifiers: ['Meta'] });
  await page.waitForTimeout(100);
  const mixedCardText = (await filmCard.innerText()).trim();
  if (mixedCardText !== 'Mixed looks') {
    failures.push(`Film card with mixed selection must show "Mixed looks" and nothing else, got "${mixedCardText}"`);
  }
  await page.locator('.thumbnail-card[data-filename="DSCF0001.RAF"]').click();
  await page.waitForTimeout(100);

  // -------------------------------------------------------------------------
  // 47. Light section changed dots for White Balance and Tone (QL-3b)
  // -------------------------------------------------------------------------
  console.log('47. Checking section-white-balance and section-tone changed dots...');
  await tablist.getByRole('tab', { name: 'Light' }).click();
  await page.waitForTimeout(100);
  const wbDot = page.locator('[data-testid="section-white-balance-changed"]');
  const toneDot = page.locator('[data-testid="section-tone-changed"]');

  if ((await wbDot.count()) !== 0) {
    failures.push('section-white-balance dot must be absent at defaults');
  }
  if ((await toneDot.count()) !== 0) {
    failures.push('section-tone dot must be absent at defaults');
  }

  await setSlider('temperature-slider', 6500);
  if (!(await wbDot.isVisible())) {
    failures.push('section-white-balance dot must be present after moving Temperature');
  }
  await page.locator('[data-testid="temperature-slider-label"]').dblclick();
  await page.waitForTimeout(100);
  if ((await wbDot.count()) !== 0) {
    failures.push('section-white-balance dot must be absent after resetting Temperature');
  }

  await setSlider('contrast-slider', 25);
  if (!(await toneDot.isVisible())) {
    failures.push('section-tone dot must be present after moving Contrast');
  }
  await page.locator('[data-testid="contrast-slider-label"]').dblclick();
  await page.waitForTimeout(100);
  if ((await toneDot.count()) !== 0) {
    failures.push('section-tone dot must be absent after resetting Contrast');
  }

  // -------------------------------------------------------------------------
  // 48. Dry run & Develop visible in viewport with no page scroll at 1024x700 & 1920x1080 (QL-3b)
  // -------------------------------------------------------------------------
  console.log('48. Checking Dry run and Develop in viewport with no page scroll across tabs at 1024x700 and 1920x1080...');
  for (const vp of [
    { width: 1024, height: 700 },
    { width: 1920, height: 1080 },
  ]) {
    await page.setViewportSize(vp);
    await page.waitForTimeout(150);
    for (const tabName of ['Look', 'Light', 'Output']) {
      await tablist.getByRole('tab', { name: tabName }).click();
      await page.waitForTimeout(80);
      const dryBox = await dryRunBtn.boundingBox();
      const devBox = await runBtn.boundingBox();
      const inVp = (box) =>
        box &&
        box.x >= 0 &&
        box.y >= 0 &&
        box.x + box.width <= vp.width + 1 &&
        box.y + box.height <= vp.height + 1;
      if (!inVp(dryBox)) {
        failures.push(`Dry run button must be fully inside viewport at ${vp.width}x${vp.height} on ${tabName} tab, got ${JSON.stringify(dryBox)}`);
      }
      if (!inVp(devBox)) {
        failures.push(`Develop button must be fully inside viewport at ${vp.width}x${vp.height} on ${tabName} tab, got ${JSON.stringify(devBox)}`);
      }
      // The shell's .content is measured by check:strip; the Develop harness has only document.scrollingElement.
      const scrollMetrics = await page.evaluate(() => ({
        scrollTop: document.scrollingElement?.scrollTop ?? 0,
        scrollHeight: document.scrollingElement?.scrollHeight ?? 0,
        innerHeight: window.innerHeight,
      }));
      if (scrollMetrics.scrollTop !== 0 || scrollMetrics.scrollHeight > scrollMetrics.innerHeight + 1) {
        failures.push(`Page must not scroll at ${vp.width}x${vp.height} on ${tabName} tab: ${JSON.stringify(scrollMetrics)}`);
      }
    }
  }

  // -------------------------------------------------------------------------
  // 49. Active tab survives unmount/remount (trip to Edit and back) & QL-3b screenshots
  // -------------------------------------------------------------------------
  console.log('49. Checking active tab survives unmount/remount and capturing QL-3b screenshots...');
  await tablist.getByRole('tab', { name: 'Output' }).click();
  await page.waitForTimeout(50);
  await page.evaluate(() => window.__unmountDevelop());
  await page.waitForSelector('#unmounted-marker', { timeout: 2000 });
  await page.evaluate(() => window.__remountDevelop());
  await page.waitForSelector('[data-testid="folder-change"]', { timeout: 2000 });
  await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 3000 });
  await page.waitForTimeout(200);
  await assertActiveTabAndPanels('Output');

  // Capture owner screenshots at 1440x900
  const ql3bOut = join(OUT, 'ql3b');
  mkdirSync(ql3bOut, { recursive: true });
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.waitForTimeout(150);

  await tablist.getByRole('tab', { name: 'Look' }).click();
  await page.waitForTimeout(150);
  await page.screenshot({ path: join(ql3bOut, 'develop-look.png') });

  await tablist.getByRole('tab', { name: 'Light' }).click();
  await page.waitForTimeout(150);
  await page.screenshot({ path: join(ql3bOut, 'develop-light.png') });

  await setSlider('temperature-slider', 6500);
  await page.waitForTimeout(150);
  await page.screenshot({ path: join(ql3bOut, 'develop-light-changed.png') });

  await tablist.getByRole('tab', { name: 'Output' }).click();
  await page.waitForTimeout(150);
  await page.screenshot({ path: join(ql3bOut, 'develop-output.png') });

  // -------------------------------------------------------------------------
  // 50. Preview image scales to fit stage and crop marks sit on image corners (QL-3b review)
  // -------------------------------------------------------------------------
  console.log('50. Checking preview-image fills stage and crop marks align with image corners at 1440x900 and 1920x1080...');
  for (const vp of [
    { width: 1440, height: 900 },
    { width: 1920, height: 1080 },
  ]) {
    await page.setViewportSize(vp);
    await page.waitForTimeout(150);
    const imgBox = await page.locator('[data-testid="preview-image"]').boundingBox();
    const dispBox = await page.locator('[data-testid="preview-container"] .preview-display').boundingBox();
    if (!imgBox || !dispBox) {
      failures.push(`Missing preview-image or preview-display boundingBox at ${vp.width}x${vp.height}`);
      continue;
    }
    const inside =
      imgBox.x >= dispBox.x - 2 &&
      imgBox.y >= dispBox.y - 2 &&
      imgBox.x + imgBox.width <= dispBox.x + dispBox.width + 2 &&
      imgBox.y + imgBox.height <= dispBox.y + dispBox.height + 2;
    const touchesHoriz =
      Math.abs(imgBox.x - dispBox.x) <= 2 &&
      Math.abs((imgBox.x + imgBox.width) - (dispBox.x + dispBox.width)) <= 2;
    const touchesVert =
      Math.abs(imgBox.y - dispBox.y) <= 2 &&
      Math.abs((imgBox.y + imgBox.height) - (dispBox.y + dispBox.height)) <= 2;
    if (!inside || (!touchesHoriz && !touchesVert)) {
      failures.push(
        `preview-image (${JSON.stringify(imgBox)}) must fit inside preview-display (${JSON.stringify(dispBox)}) and touch two opposite sides at ${vp.width}x${vp.height}`,
      );
    }

    const tl = await page.locator('.crop-mark--tl').boundingBox();
    const tr = await page.locator('.crop-mark--tr').boundingBox();
    const bl = await page.locator('.crop-mark--bl').boundingBox();
    const br = await page.locator('.crop-mark--br').boundingBox();
    if (!tl || !tr || !bl || !br) {
      failures.push(`Missing crop mark boundingBox at ${vp.width}x${vp.height}`);
      continue;
    }
    const tol = 2;
    if (
      Math.abs(tl.x - imgBox.x) > tol ||
      Math.abs(tl.y - imgBox.y) > tol ||
      Math.abs((tr.x + tr.width) - (imgBox.x + imgBox.width)) > tol ||
      Math.abs(tr.y - imgBox.y) > tol ||
      Math.abs(bl.x - imgBox.x) > tol ||
      Math.abs((bl.y + bl.height) - (imgBox.y + imgBox.height)) > tol ||
      Math.abs((br.x + br.width) - (imgBox.x + imgBox.width)) > tol ||
      Math.abs((br.y + br.height) - (imgBox.y + imgBox.height)) > tol
    ) {
      failures.push(
        `Crop marks must align within 2px of preview-image corners at ${vp.width}x${vp.height}: img=${JSON.stringify(imgBox)}, tl=${JSON.stringify(tl)}, tr=${JSON.stringify(tr)}, bl=${JSON.stringify(bl)}, br=${JSON.stringify(br)}`,
      );
    }
  }

  // -------------------------------------------------------------------------
  // 51. Histogram visible on all three tabs, pixel count matches stub image,
  //     and switching photographs updates the histogram (QL-3c)
  // -------------------------------------------------------------------------
  console.log('51. Checking Develop histogram across all three tabs and photo switches...');
  for (const tabName of ['Look', 'Light', 'Output']) {
    await tablist.getByRole('tab', { name: tabName }).click();
    await page.waitForTimeout(80);
    const histVisible = await page.locator('.preview-display__histogram').isVisible();
    const plotVisible = await page.locator('.preview-display__histogram [data-testid="histogram-plot"]').isVisible();
    if (!histVisible || !plotVisible) {
      failures.push(`Histogram must be visible on ${tabName} tab`);
    }
  }
  await tablist.getByRole('tab', { name: 'Look' }).click();
  await page.waitForTimeout(80);

  const histPixels = await page.evaluate(() => window.__DEVELOP_STUB__.lastHistogramPixels);
  if (histPixels !== 64 * 64) {
    failures.push(`Expected stub histogram pixel count ${64 * 64}, got ${histPixels}`);
  }
  const pathBefore = await page
    .locator('[data-testid="histogram-plot"] path.histogram__channel')
    .first()
    .getAttribute('d');

  // Switch to another photograph and confirm histogram counts change
  await page.locator('.thumbnail-card', { hasText: 'DSCF0002.RAF' }).click();
  await page.waitForTimeout(150);
  const pathAfter = await page
    .locator('[data-testid="histogram-plot"] path.histogram__channel')
    .first()
    .getAttribute('d');
  if (!pathBefore || !pathAfter || pathBefore === pathAfter) {
    failures.push('Histogram plot paths must update when switching photographs');
  }

  // -------------------------------------------------------------------------
  // 52. EXIF shot-caption for a photograph and absent for null photograph (QL-3c)
  // -------------------------------------------------------------------------
  console.log('52. Checking EXIF shot-caption for present and null photographs...');
  await page.locator('.thumbnail-card', { hasText: 'DSCF0001.RAF' }).click();
  await page.waitForTimeout(150);
  const captionText = await page.locator('[data-testid="shot-caption"]').textContent();
  if (captionText?.trim() !== 'Panasonic DMC-LX100 · ISO 200 · 1/250 s · 24 mm') {
    failures.push(`Expected shot-caption "Panasonic DMC-LX100 · ISO 200 · 1/250 s · 24 mm", got "${captionText}"`);
  }

  // DSCF0006.RAF returns null from stub developShotInfo -> no empty element rendered
  await page.locator('.thumbnail-card', { hasText: 'DSCF0006.RAF' }).click();
  await page.waitForTimeout(150);
  const nullCaptionCount = await page.locator('[data-testid="shot-caption"]').count();
  if (nullCaptionCount !== 0) {
    failures.push(`Expected no shot-caption element when developShotInfo returns null, got ${nullCaptionCount}`);
  }

  // -------------------------------------------------------------------------
  // 53. Preview image still touches two opposite sides of stage with shot-caption shown (QL-3c)
  // -------------------------------------------------------------------------
  console.log('53. Checking preview-image fills stage with shot-caption shown at 1440x900 and 1920x1080...');
  await page.locator('.thumbnail-card', { hasText: 'DSCF0001.RAF' }).click();
  await page.waitForTimeout(150);
  for (const vp of [
    { width: 1440, height: 900 },
    { width: 1920, height: 1080 },
  ]) {
    await page.setViewportSize(vp);
    await page.waitForTimeout(150);
    const captionVisible = await page.locator('[data-testid="shot-caption"]').isVisible();
    if (!captionVisible) {
      failures.push(`shot-caption must be visible at ${vp.width}x${vp.height}`);
    }
    const imgBox = await page.locator('[data-testid="preview-image"]').boundingBox();
    const dispBox = await page.locator('[data-testid="preview-container"] .preview-display').boundingBox();
    if (!imgBox || !dispBox) {
      failures.push(`Missing preview-image or preview-display boundingBox with caption at ${vp.width}x${vp.height}`);
      continue;
    }
    const touchesHoriz =
      Math.abs(imgBox.x - dispBox.x) <= 2 &&
      Math.abs((imgBox.x + imgBox.width) - (dispBox.x + dispBox.width)) <= 2;
    const touchesVert =
      Math.abs(imgBox.y - dispBox.y) <= 2 &&
      Math.abs((imgBox.y + imgBox.height) - (dispBox.y + dispBox.height)) <= 2;
    if (!touchesHoriz && !touchesVert) {
      failures.push(`preview-image must touch two opposite sides of preview-display with shot-caption at ${vp.width}x${vp.height}`);
    }
  }

  // -------------------------------------------------------------------------
  // 54. Film card: ISO, print_name (absent for slide), and engine credit (QL-3c)
  // -------------------------------------------------------------------------
  console.log('54. Checking film card ISO, print_name and credit across stocks...');
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.locator('[data-testid="look-select"]').selectOption('film:kodak_portra_400');
  await page.waitForTimeout(100);
  const portraCardText = await page.locator('[data-testid="film-card"]').textContent();
  const portraPrintText = await page.locator('[data-testid="film-print"]').textContent();
  const portraCreditText = await page.locator('[data-testid="film-credit"]').textContent();
  if (!portraCardText?.includes('ISO 400')) {
    failures.push(`Portra 400 film card must show ISO 400, got "${portraCardText}"`);
  }
  if (!portraPrintText?.includes('Printed on Kodak Professional Portra Endura')) {
    failures.push(`Portra 400 film-print must show Printed on Kodak Professional Portra Endura, got "${portraPrintText}"`);
  }
  if (!portraCreditText?.includes('spektrafilm')) {
    failures.push(`Portra 400 film-credit must name spektrafilm, got "${portraCreditText}"`);
  }

  // Slide: no film-print element
  await page.locator('[data-testid="look-select"]').selectOption('film:kodak_ektachrome_100');
  await page.waitForTimeout(100);
  const slidePrintCount = await page.locator('[data-testid="film-print"]').count();
  if (slidePrintCount !== 0) {
    failures.push(`Slide stock must have no film-print element, got ${slidePrintCount}`);
  }

  // Qlick Lab negative: ISO, print_name, and Qlick Lab credit + capture QL-3c screenshot
  await page.locator('[data-testid="look-select"]').selectOption('film:kodak_vision3_250d');
  await page.waitForTimeout(150);
  const qlCardText = await page.locator('[data-testid="film-card"]').textContent();
  const qlPrintText = await page.locator('[data-testid="film-print"]').textContent();
  const qlCreditText = await page.locator('[data-testid="film-credit"]').textContent();
  if (!qlCardText?.includes('ISO 250')) {
    failures.push(`Vision3 250D film card must show ISO 250, got "${qlCardText}"`);
  }
  if (!qlPrintText?.includes('Printed on Kodak Vision 2383')) {
    failures.push(`Vision3 250D film-print must show Printed on Kodak Vision 2383, got "${qlPrintText}"`);
  }
  if (!qlCreditText?.includes('Qlick Lab')) {
    failures.push(`Vision3 250D film-credit must name Qlick Lab, got "${qlCreditText}"`);
  }

  const ql3cOut = join(OUT, 'ql3c');
  mkdirSync(ql3cOut, { recursive: true });
  await page.screenshot({ path: join(ql3cOut, 'develop-ql3c-look.png') });

  // -------------------------------------------------------------------------
  // 55. At 1024x700 with histogram open, Dry run and Develop stay inside viewport
  //     and the page does not scroll (QL-3c)
  // -------------------------------------------------------------------------
  console.log('55. Checking 1024x700 layout with histogram open...');
  await page.setViewportSize({ width: 1024, height: 700 });
  await page.waitForTimeout(150);
  for (const tabName of ['Look', 'Light', 'Output']) {
    await tablist.getByRole('tab', { name: tabName }).click();
    await page.waitForTimeout(80);
    if (!(await page.locator('.preview-display__histogram').isVisible())) {
      failures.push(`Histogram must be visible on stage on ${tabName} tab at 1024x700`);
    }
    const dryBox = await dryRunBtn.boundingBox();
    const devBox = await runBtn.boundingBox();
    if (!dryBox || dryBox.y < 0 || dryBox.y + dryBox.height > 700) {
      failures.push(`Dry run button must be inside 1024x700 viewport with histogram open on ${tabName} tab: ${JSON.stringify(dryBox)}`);
    }
    if (!devBox || devBox.y < 0 || devBox.y + devBox.height > 700) {
      failures.push(`Develop button must be inside 1024x700 viewport with histogram open on ${tabName} tab: ${JSON.stringify(devBox)}`);
    }
    const scrollMetrics = await page.evaluate(() => ({
      scrollTop: document.scrollingElement?.scrollTop ?? 0,
      scrollHeight: document.scrollingElement?.scrollHeight ?? 0,
      innerHeight: window.innerHeight,
    }));
    if (scrollMetrics.scrollTop !== 0 || scrollMetrics.scrollHeight > scrollMetrics.innerHeight + 1) {
      failures.push(`Page must not scroll at 1024x700 with histogram open on ${tabName} tab: ${JSON.stringify(scrollMetrics)}`);
    }
  }

  // -------------------------------------------------------------------------
  // 56. decodeDevelopFrame rejects truncated buffers and wrong magic (QL-3c)
  // -------------------------------------------------------------------------
  console.log('56. Checking decodeDevelopFrame error handling...');
  const decoderErrors = await page.evaluate(() => {
    const decode = window.__DEVELOP_STUB__.decodeDevelopFrame;
    const errs = { short: false, magic: false };
    try {
      decode(new Uint8Array(10));
    } catch {
      errs.short = true;
    }
    try {
      const bad = new Uint8Array(4112);
      bad[0] = 0x42; // B
      bad[1] = 0x41; // A
      bad[2] = 0x44; // D
      bad[3] = 0x31; // 1
      decode(bad);
    } catch {
      errs.magic = true;
    }
    return errs;
  });
  if (!decoderErrors.short) {
    failures.push('decodeDevelopFrame must throw on a 10-byte buffer');
  }
  if (!decoderErrors.magic) {
    failures.push('decodeDevelopFrame must throw on a wrong magic');
  }

  // -------------------------------------------------------------------------
  // 57. UI-16: folder row collapses when open, Change.../Done/Esc, empty/error row
  // -------------------------------------------------------------------------
  console.log('57. Checking UI-16 Develop folder row collapse and Change.../Done/Esc...');
  const chipState = await page.evaluate(() => {
    const name = document.querySelector('.topbar-folder-chip__name');
    const row = document.querySelector('header.top-bar');
    const count = document.querySelector('.photo-count')?.textContent?.trim();
    return {
      rowPresent: Boolean(row),
      chipText: name?.textContent?.trim(),
      chipTitle: name?.getAttribute('title'),
      count,
    };
  });
  if (
    chipState.rowPresent ||
    chipState.chipText !== 'RAW' ||
    chipState.chipTitle !== '/Volumes/Photos/RAW' ||
    chipState.count !== '6 photographs'
  ) {
    failures.push(`57: unexpected collapsed Develop chip state: ${JSON.stringify(chipState)}`);
  }

  await page.locator('[data-testid="folder-change"]').click();
  await page.waitForSelector('header.top-bar', { timeout: 2000 });
  const focus57 = await page.evaluate(() => {
    const inp = document.querySelector('input[placeholder="/path/to/raw/photos"]');
    return {
      focused: document.activeElement === inp,
      selectedLen: inp ? (inp.selectionEnd - inp.selectionStart) : 0,
      valLen: inp ? inp.value.length : 0,
    };
  });
  if (!focus57.focused || focus57.selectedLen !== focus57.valLen || focus57.valLen === 0) {
    failures.push(`57: Change... must focus and select RAW folder input: ${JSON.stringify(focus57)}`);
  }

  await page.locator('[data-testid="folder-done"]').click();
  await page.waitForTimeout(50);
  if ((await page.locator('header.top-bar').count()) !== 0) {
    failures.push('57: Done must collapse Develop folder row');
  }

  await page.locator('[data-testid="folder-change"]').click();
  await page.waitForSelector('header.top-bar', { timeout: 2000 });
  await page.keyboard.press('Escape');
  await page.waitForTimeout(50);
  if ((await page.locator('header.top-bar').count()) !== 0) {
    failures.push('57: Esc in Develop folder field must collapse row');
  }

  await page.locator('[data-testid="folder-change"]').click();
  await page.waitForSelector('header.top-bar', { timeout: 2000 });
  await folderInput.fill('/Volumes/Photos/folder2');
  await folderInput.press('Enter');
  await page.waitForSelector('.thumbnail-card:nth-child(2)', { timeout: 3000 });
  await page.waitForTimeout(150);
  if ((await page.locator('header.top-bar').count()) !== 0) {
    failures.push('57: Opening another folder must collapse Develop folder row');
  }

  // Empty folder keeps row open
  await page.reload({ waitUntil: 'networkidle' });
  await page.waitForSelector('header.top-bar', { timeout: 2000 });
  if ((await page.locator('header.top-bar').count()) === 0) {
    failures.push('57: Empty folder must keep row open');
  }

  // -------------------------------------------------------------------------
  // 58. UI-16 Addendum E: Develop histogram on stage, H/button toggle, reload, number input guard, stage fit
  // -------------------------------------------------------------------------
  console.log('58. Checking UI-16 Develop stage histogram, H shortcut, reload, and stage fit...');
  await page.setViewportSize({ width: 1280, height: 800 });
  await folderInput.fill('/Volumes/Photos/RAW');
  await folderInput.press('Enter');
  await page.waitForSelector('.thumbnail-card:nth-child(6)', { timeout: 3000 });
  await page.locator('.thumbnail-card:nth-child(1)').click();
  await page.waitForSelector('[data-testid="preview-image"]', { timeout: 3000 });
  await page.waitForTimeout(150);

  const stageHistMetrics = await page.evaluate(() => {
    const hist = document.querySelector('.preview-display__histogram');
    const stage = document.querySelector('.preview-display');
    const inPanel = document.querySelectorAll('.controls-panel [data-testid="histogram"]').length;
    if (!hist || !stage) return null;
    const h = hist.getBoundingClientRect();
    const s = stage.getBoundingClientRect();
    return {
      width: h.width,
      topOffset: h.top - s.top,
      rightOffset: s.right - h.right,
      inPanel,
    };
  });
  if (
    !stageHistMetrics ||
    stageHistMetrics.inPanel !== 0 ||
    Math.abs(stageHistMetrics.width - 280) > 1 ||
    Math.abs(stageHistMetrics.topOffset - 12) > 2 ||
    Math.abs(stageHistMetrics.rightOffset - 12) > 2
  ) {
    failures.push(`58: Develop stage histogram metrics unexpected: ${JSON.stringify(stageHistMetrics)}`);
  }

  // Stage fit & crop marks with histogram shown (QL-3b step 50)
  const fitWithHist = await page.evaluate(() => {
    const stage = document.querySelector('.preview-display')?.getBoundingClientRect();
    const img = document.querySelector('[data-testid="preview-image"]')?.getBoundingClientRect();
    const tl = document.querySelector('.crop-mark--tl')?.getBoundingClientRect();
    const br = document.querySelector('.crop-mark--br')?.getBoundingClientRect();
    if (!stage || !img || !tl || !br) return null;
    const touchesH = Math.abs(img.left - stage.left) <= 2 && Math.abs(img.right - stage.right) <= 2;
    const touchesV = Math.abs(img.top - stage.top) <= 2 && Math.abs(img.bottom - stage.bottom) <= 2;
    const marksOk =
      Math.abs(tl.left - img.left) <= 2 &&
      Math.abs(tl.top - img.top) <= 2 &&
      Math.abs(br.right - img.right) <= 2 &&
      Math.abs(br.bottom - img.bottom) <= 2;
    return { touchesTwo: touchesH || touchesV, marksOk };
  });
  if (!fitWithHist || !fitWithHist.touchesTwo || !fitWithHist.marksOk) {
    failures.push(`58: Stage fit/crop marks failed with histogram shown: ${JSON.stringify(fitWithHist)}`);
  }

  // H toggles off and on
  const devHistLoc = page.locator('.preview-display__histogram');
  const devHistBtn = page.locator('[data-testid="histogram-toggle"]');
  await page.keyboard.press('h');
  await page.waitForTimeout(50);
  if (await devHistLoc.isVisible()) {
    failures.push('58: H should hide Develop stage histogram');
  }
  await page.keyboard.press('h');
  await page.waitForTimeout(50);
  if (!(await devHistLoc.isVisible())) {
    failures.push('58: H should show Develop stage histogram again');
  }

  // Button toggles off and survives reload
  await devHistBtn.click();
  await page.waitForTimeout(50);
  if ((await devHistLoc.isVisible()) || (await devHistBtn.getAttribute('aria-pressed')) !== 'false') {
    failures.push('58: Histogram button should hide Develop histogram and set aria-pressed="false"');
  }
  await page.reload({ waitUntil: 'networkidle' });
  await folderInput.fill('/Volumes/Photos/RAW');
  await folderInput.press('Enter');
  await page.waitForSelector('[data-testid="preview-image"]', { timeout: 3000 });
  await page.waitForTimeout(100);
  if (await devHistLoc.isVisible()) {
    failures.push('58: Hidden histogram state must survive reload');
  }

  // Toggle back on via button, then test H in number input
  await devHistBtn.click();
  await page.waitForTimeout(50);
  if (!(await devHistLoc.isVisible())) {
    failures.push('58: Histogram button should show Develop histogram');
  }
  await tablist.getByRole('tab', { name: 'Output' }).click();
  await page.waitForTimeout(80);
  const numInput = page.locator('input[data-testid="long-edge-input"]');
  await numInput.focus();
  await page.keyboard.press('h');
  await page.waitForTimeout(50);
  if (!(await devHistLoc.isVisible())) {
    failures.push('58: H typed in a number input must not toggle Develop histogram');
  }
  await numInput.blur();
  await page.evaluate(() => localStorage.removeItem('rollchrome.develop.histogramVisible'));
} catch (err) {
  failures.push(`Test execution threw: ${err instanceof Error ? err.stack : String(err)}`);
} finally {
  await browser.close();
  await server.close();
}

if (failures.length > 0) {
  console.error('\ncheck:develop FAILED:');
  for (const f of failures) {
    console.error(`- ${f}`);
  }
  process.exit(1);
} else {
  console.log('\ncheck:develop PASSED: all 58 checks verified successfully.');
}

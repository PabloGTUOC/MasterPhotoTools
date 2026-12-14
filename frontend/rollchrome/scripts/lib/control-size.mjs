/**
 * Shared control-size helper for Rollchrome browser audits (UI-17).
 *
 * Inside Edit's `aside.adjustment-panel` and Develop's `aside.controls-panel`,
 * controls are held to 31.5 px (32 px compact rule); everywhere else they stay
 * at 39.5 px (40 px rule). Sliders' 28 px number inputs sit inside a 32 px
 * `.adjustment-slider` row and count as the row.
 */

export function minSizeFor(el) {
  return el.closest('.adjustment-panel, .controls-panel') ? 31.5 : 39.5;
}

export function controlBoxFor(el) {
  const target = el.matches('input.adjustment-slider__number')
    ? el.closest('.adjustment-slider') ?? el
    : el;
  return target.getBoundingClientRect();
}

export async function measureControl(handleOrLocator) {
  return handleOrLocator.evaluate((el) => {
    const minSize = el.closest('.adjustment-panel, .controls-panel') ? 31.5 : 39.5;
    const target = el.matches('input.adjustment-slider__number')
      ? el.closest('.adjustment-slider') ?? el
      : el;
    const rect = target.getBoundingClientRect();
    return {
      width: rect.width,
      height: rect.height,
      minSize,
    };
  });
}

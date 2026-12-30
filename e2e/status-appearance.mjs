import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { foto, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const tokens = {
  success: '--status-subscribed',
  warning: '--status-pending',
  error: '--status-undeliverable',
  neutral: '--status-inactive',
};

/** Check the visible word and the actual icon and text colours in both themes. */
export async function assertStatus(page, scope, tone, word) {
  await scope.waitFor({ state: 'visible', timeout: 10000 });
  const icon = scope.locator('svg[data-status-tone]');
  assert.equal(await icon.count(), 1, `expected one status symbol for "${word}"`);
  assert.equal(await icon.getAttribute('data-status-tone'), tone, word);
  assert.equal(await icon.getAttribute('aria-hidden'), 'true');
  const label = scope.getByText(word, { exact: typeof word === 'string' });
  await label.waitFor({ state: 'visible', timeout: 5000 });

  const contrast = (element) => {
    const canvas = document.createElement('canvas').getContext('2d');
    const pixels = (color) => {
      canvas.clearRect(0, 0, 1, 1);
      canvas.fillStyle = color;
      canvas.fillRect(0, 0, 1, 1);
      return [...canvas.getImageData(0, 0, 1, 1).data];
    };
    const layers = [];
    for (let node = element; node; node = node.parentElement) {
      const color = pixels(getComputedStyle(node).backgroundColor);
      layers.push(color);
      if (color[3] === 255) break;
    }
    const background = layers.reverse().reduce((under, over) => {
      const alpha = over[3] / 255;
      return under.map((channel, index) => channel * (1 - alpha) + over[index] * alpha);
    }, [255, 255, 255]);
    const luminance = (channels) => channels.slice(0, 3).map((value) => {
      const s = value / 255;
      return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
    }).reduce((sum, channel, index) => sum + channel * [0.2126, 0.7152, 0.0722][index], 0);
    const a = luminance(pixels(getComputedStyle(element).color));
    const b = luminance(background);
    return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
  };
  for (const scheme of ['light', 'dark']) {
    await setScreenshotColorScheme(page, scheme);
    const [color, token] = await icon.evaluate((element, name) => {
      const style = getComputedStyle(element);
      return [style.color, style.getPropertyValue(name).trim()];
    }, tokens[tone]);
    // Computed colour may be serialized as rgb() or an expanded wide-gamut colour.
    const painted = await page.evaluate((colors) => colors.map((value) => {
      const canvas = document.createElement('canvas').getContext('2d');
      canvas.fillStyle = value;
      canvas.fillRect(0, 0, 1, 1);
      return [...canvas.getImageData(0, 0, 1, 1).data];
    }), [color, token]);
    assert.deepEqual(painted[0], painted[1], `${word}: ${scheme} status colour`);
    const symbolRatio = await icon.evaluate(contrast);
    const textRatio = await label.evaluate(contrast);
    assert.ok(symbolRatio >= 3, `${word}: ${scheme} symbol contrast ${symbolRatio.toFixed(2)}:1`);
    assert.ok(textRatio >= 4.5, `${word}: ${scheme} text contrast ${textRatio.toFixed(2)}:1`);
    console.log(`Status "${await label.innerText()}" ${scheme}: symbol ${symbolRatio.toFixed(2)}:1, text ${textRatio.toFixed(2)}:1`);
  }
  await setScreenshotColorScheme(page, 'light');
}

/** CI evidence from the running app with test data, in the three review sizes. */
export async function statusPictures(page, name, caption, target) {
  const dir = process.env.STATUS_REVIEW_IMAGES;
  if (!dir) return;
  await mkdir(dir, { recursive: true });
  const viewport = page.viewportSize();
  for (const [device, width, height] of [['Rechner', 1280, 900], ['Tablet', 820, 1024], ['Handy', 390, 844]]) {
    await page.setViewportSize({ width, height });
    for (const [scheme, theme] of [['light', 'hell'], ['dark', 'dunkel']]) {
      await setScreenshotColorScheme(page, scheme);
      const anchor = typeof target === 'function' ? await target(device) : target;
      if (anchor) await anchor.scrollIntoViewIfNeeded();
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${name} scrolls sideways on ${device}`);
      await foto(page, `${dir}/${name}-${device.toLowerCase()}-${theme}.png`, {
        handy: device === 'Handy',
        caption: `${device}, ${theme}. Hier prüfen: ${caption}`,
      });
    }
  }
  await page.setViewportSize(viewport);
  await setScreenshotColorScheme(page, 'light');
}

// Contact sheets must keep desktop pictures readable. Run: node --test e2e/ui-check/sheets.test.mjs
import assert from 'node:assert/strict';
import test from 'node:test';
import { planSheets } from './sheets.mjs';

const BROWSERS = ['chromium', 'firefox', 'webkit'];
const WIDTHS = [390, 768, 1024, 1440, 1920];
const pictures = (file, hash = (b, w) => `${b}${w}${file}`) => BROWSERS.flatMap((browser) => WIDTHS.map((width) => ({ browser, width, file, hash: hash(browser, width) })));

test('pictures keep their own size and no empty space is added around them', () => {
  for (const sheet of planSheets(pictures('account--loaded--dark.jpg').concat(pictures('account--click-3-name--light.jpg')))) {
    // Only a margin: a fixed cell size would shrink tall pictures or pad short ones.
    assert.match(sheet.geometry, /^\+\d+\+\d+$/, sheet.name);
    // A viewer scales a sheet down to about 2900 px; wider ones are unreadable again.
    assert.ok(sheet.columns * Math.max(...sheet.tiles.map((t) => t.width)) <= 2 * 1920, `${sheet.name}: ${sheet.columns} columns`);
  }
});

test('every picture is on exactly one sheet', () => {
  const all = pictures('tags--loaded--light.jpg').concat(pictures('movement-open-dialog-dark--00.jpg'), pictures('movement-open-dialog-dark--01.jpg'));
  const shown = planSheets(all).flatMap((s) => s.tiles.map((t) => `${t.browser}/${t.width}/${t.file}`));
  assert.deepEqual(shown.sort(), all.map((t) => `${t.browser}/${t.width}/${t.file}`).sort());
});

test('the click number differs between widths, the label does not', () => {
  const sheets = planSheets([{ browser: 'chromium', width: 390, file: 'a--click-2-x--dark.jpg', hash: '1' }, { browser: 'chromium', width: 768, file: 'a--click-5-x--dark.jpg', hash: '2' }]);
  assert.equal(sheets.length, 1);
});

test('a sheet with exactly the same pictures as another one is not made twice', () => {
  const same = (file) => pictures(file, (b, w) => `${b}${w}`);
  assert.equal(planSheets(same('a--click-1-x--light.jpg').concat(same('a--click-2-y--light.jpg'))).length, planSheets(same('a--click-1-x--light.jpg')).length);
});

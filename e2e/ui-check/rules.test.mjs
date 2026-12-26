// Every measurement rule must report its defect on a small page and stay quiet on the fixed version.
// Run: node e2e/ui-check/rules.test.mjs  (needs Playwright in scripts/node_modules; BROWSER=chromium|firefox|webkit)
import assert from 'node:assert/strict';
import * as playwright from '../../scripts/node_modules/playwright/index.mjs';
import { measure } from './rules.mjs';

const BASE_CSS = '*{border:0 solid}button{border-width:1px}body{margin:0;font:16px/1.4 sans-serif;background:#eceeef;color:#111}';
const CASES = [
  ['truncated',
    '<span style="display:block;width:40px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">Beispielpraxis</span>',
    '<span style="display:block;width:200px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">Beispielpraxis</span>'],
  ['mid-word-break',
    '<p style="width:120px;word-break:break-all">Seine Anmeldeseite: https://example.test/subscribe</p>',
    '<p style="width:600px">Seine Anmeldeseite: https://example.test/subscribe</p>'],
  ['sideways-scroll',
    '<div style="width:2000px">zu breit</div>',
    '<div style="width:100px">passt</div>'],
  ['covered-control',
    '<div style="position:relative;width:200px"><button>Los</button><div style="position:absolute;inset:0;background:#fff">Decke</div></div>',
    '<div><button>Los</button></div>'],
  ['low-contrast',
    '<p style="color:#999;background:#fff">kaum lesbar</p>',
    '<p style="color:#222;background:#fff">gut lesbar</p>'],
  ['square-bar',
    '<div style="margin:40px;width:600px;height:60px;background:#fff"><button>Gestalten</button><button>HTML</button></div>',
    '<div style="margin:40px;width:600px;height:60px;background:#fff;border-radius:12px;padding:0 12px"><button>Gestalten</button><button>HTML</button></div>'],
  ['uneven-tile-inset',
    '<div style="background:#ddd;width:260px;height:60px;display:flex;align-items:center;padding-left:24px"><span style="background:#fff;width:52px;height:52px;display:grid;place-content:center"><svg width="20" height="20"></svg></span></div>',
    '<div style="background:#ddd;width:260px;height:60px;display:flex;align-items:center;padding-left:4px"><span style="background:#fff;width:52px;height:52px;display:grid;place-content:center"><svg width="20" height="20"></svg></span></div>'],
  // The tile of a sidebar head: a little off is visible once hover paints the surface.
  ['uneven-tile-inset',
    '<div style="background:#1b282b0d;width:240px;height:40px;display:flex;align-items:center;padding-left:8px"><span style="background:#fff;width:40px;height:40px;display:grid;place-content:center"><svg width="20" height="20"></svg></span></div>',
    '<div style="background:#ddd;width:240px;height:56px;display:flex;align-items:center;padding-left:8px"><span style="background:#fff;width:40px;height:40px;display:grid;place-content:center"><svg width="20" height="20"></svg></span></div>'],
  ['green-surface',
    '<div style="background:#cdeccf;width:300px;height:60px">fertig</div>',
    '<div style="width:8px;height:8px;border-radius:50%;background:#1a7f37"></div>'],
  ['passed-step-not-green',
    '<ul><li><span style="color:#444"><svg class="lucide lucide-check" width="16" height="16"></svg></span>Verbindung aufbauen</li></ul>',
    '<ul><li><span style="color:#1a7f37"><svg class="lucide lucide-check" width="16" height="16"></svg></span>Verbindung aufbauen</li></ul>'],
  ['critical-not-red',
    '<span style="background:#eee;color:#333">Änderung noch nicht übernommen</span>',
    '<span style="color:#b3261e">Änderung noch nicht übernommen</span>'],
  ['orange-button-dark-text',
    '<button style="background:#e5883f;color:#1a1a1a;border:0;padding:12px">Speichern</button>',
    '<button style="background:#b83e00;color:#fff;border:0;padding:12px">Speichern</button>'],
];
// Situations that look like a defect to a naive measurement and must stay quiet.
const QUIET = [
  // The tick of a chosen box or of a button is no passed step.
  ['passed-step-not-green', '<ul><li><button role="checkbox" aria-checked="true"><svg class="lucide-check" width="14" height="14" style="color:#fff"></svg></button></li></ul>'],
  // The name of a reader page is a label, not a notice.
  ['critical-not-red', '<h3 style="color:#111">Link abgelaufen</h3>'],
  ['covered-control', '<div style="height:40px;overflow:auto"><div style="height:60px"></div><button>weiter unten</button></div><div style="height:60px;margin-top:0">danach</div>'],
  ['uneven-tile-inset', '<div style="background:#ddd;width:600px;height:48px;display:flex;justify-content:flex-end;align-items:center"><button style="background:#fff;width:32px;height:32px"><svg width="16" height="16"></svg></button></div>'],
  ['mid-word-break', '<p style="width:60px;word-break:break-all">[a](bbbbbbbbbbbbbbbbbbbbbbbb)</p>'],
];

const type = playwright[process.env.BROWSER || 'chromium'];
const browser = await type.launch();
const page = await browser.newPage({ viewport: { width: 900, height: 600 } });
const failures = [];
for (const [rule, broken, fixed] of CASES) {
  for (const [body, expected] of [[broken, true], [fixed, false]]) {
    await page.setContent(`<!doctype html><meta charset="utf-8"><style>${BASE_CSS}</style><main>${body}</main>`);
    const found = (await page.evaluate(measure)).map((f) => f.rule);
    if (found.includes(rule) !== expected) failures.push(`${rule}: ${expected ? 'missed' : 'false alarm'} (found: ${found.join(', ') || 'nothing'})`);
  }
}
for (const [rule, body] of QUIET) {
  await page.setContent(`<!doctype html><meta charset="utf-8"><style>${BASE_CSS}</style><main>${body}</main>`);
  if ((await page.evaluate(measure)).some((f) => f.rule === rule)) failures.push(`${rule}: false alarm`);
}
await browser.close();
assert.deepEqual(failures, []);
console.log(`rules: ${CASES.length} defects found, fixed versions quiet.`);

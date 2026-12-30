// Every measurement rule must report its defect on a small page and stay quiet on the fixed version.
// Run: node e2e/ui-check/rules.test.mjs  (needs Playwright in scripts/node_modules; BROWSER=chromium|firefox|webkit)
import assert from 'node:assert/strict';
import * as playwright from '../../scripts/node_modules/playwright/index.mjs';
import { draftCardShowsMail, switchScheme, measure } from './rules.mjs';
import { filmMovement, holdTransitions } from './motion.mjs';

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
  // The settings of a block at the lower edge lay under the sidebar (1.2.0).
  ['covered-control',
    '<aside style="position:fixed;z-index:2;left:0;top:0;bottom:0;width:240px;background:#fff">Menü</aside><section style="position:fixed;left:0;right:0;bottom:0;height:120px;background:#fff"><button>Darunter einfügen</button></section>',
    '<aside style="position:fixed;z-index:2;left:0;top:0;bottom:0;width:240px;background:#fff">Menü</aside><section style="position:fixed;left:250px;right:0;bottom:0;height:120px;background:#fff"><button>Darunter einfügen</button></section>'],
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
  ['cut-off-sideways', '<div style="overflow-x:auto;width:300px"><table style="width:500px"><tr><td>Adresse</td><td>Herkunft</td></tr></table></div>',
    '<div style="overflow-x:auto;width:600px"><table style="width:500px"><tr><td>Adresse</td><td>Herkunft</td></tr></table></div>'],
  ['destructive-not-red', '<button>Endgültig löschen</button>', '<button style="background:#b00020;color:#fff">Endgültig löschen</button>'],
  ['stacked-row-buttons', '<ul><li style="width:800px"><button>Ändern</button><br><button>Löschen</button></li></ul>', '<ul><li style="width:800px"><button>Ändern</button> <button>Löschen</button></li></ul>'],
  ['wrapped-number', '<p style="width:40px;overflow-wrap:anywhere">1234567890</p>', '<p>1234567890</p>'],
  ['text-at-edge', '<p>Hinweis am Rand</p>', '<p style="margin-left:20px">Hinweis mit Abstand</p>'],
  ['outside-bar', '<div role="toolbar" style="height:30px;background:#eee;margin-top:40px"><button style="position:relative;top:-20px">Fassung festhalten</button></div>',
    '<div role="toolbar" style="height:30px;background:#eee;margin-top:40px"><button>Fassung festhalten</button></div>'],
];
// Situations that look like a defect to a naive measurement and must stay quiet.
const QUIET = [
  ['text-at-edge', '<p style="margin-left:700px;width:150px;overflow:hidden;white-space:nowrap;text-overflow:ellipsis">Absender: eine Beispielpraxis am Stadtpark mit langem Namen</p>'],
  // The tick of a chosen box or of a button is no passed step.
  ['passed-step-not-green', '<ul><li><button role="checkbox" aria-checked="true"><svg class="lucide-check" width="14" height="14" style="color:#fff"></svg></button></li></ul>'],
  // The name of a reader page is a label, not a notice.
  ['critical-not-red', '<h3 style="color:#111">Link abgelaufen</h3>'],
  ['covered-control', '<div style="height:40px;overflow:auto"><div style="height:60px"></div><button>weiter unten</button></div><div style="height:60px;margin-top:0">danach</div>'],
  // An open dialog lies over the sidebar on purpose.
  ['covered-control', '<aside style="position:fixed;left:0;top:0;bottom:0;width:240px;background:#fff"><button>Übersicht</button></aside><div style="position:fixed;inset:0;background:#0006"></div><div role="dialog" style="position:fixed;left:0;top:0;width:400px;height:200px;background:#fff">Darstellung</div>'],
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
// A mail that declares dark colours in its head stands on a dark canvas: white text on it is readable.
await page.emulateMedia({ colorScheme: 'dark' });
await page.setContent('<!doctype html><meta name="color-scheme" content="light dark"><p style="color:#fff">helle Schrift</p>');
if ((await page.evaluate(measure)).some((f) => f.rule === 'low-contrast')) failures.push('low-contrast: false alarm on the dark canvas of a mail');
await page.emulateMedia({ colorScheme: 'light' });
// A long link in a mail has to break somewhere; an address cut up in the administration is a defect.
const LINK = '<p style="width:120px;overflow-wrap:anywhere">https://example.test/setup?token=abcdefghijklmnopqrstuvwxyz</p>';
for (const mail of [true, false]) {
  await page.setContent(`<!doctype html><style>${BASE_CSS}</style>${LINK}`);
  if ((await page.evaluate(measure, { mail })).some((f) => f.rule === 'mid-word-break') === mail) failures.push(`mid-word-break: ${mail ? 'false alarm on a link in a mail' : 'missed an address in the administration'}`);
}
// The card of a draft shows its mail in a sandboxed frame: the program cannot read it, the browser driver can.
for (const [mail, expected] of [['Tannenzweig', true], ['', false]]) {
  await page.setContent(`<main><div><input type="checkbox"><h3>Einladung</h3><iframe sandbox="" loading="lazy" srcdoc="<p>${mail}</p>"></iframe></div></main>`);
  const shows = await draftCardShowsMail(page, 'Tannenzweig', 'Einladung');
  if (shows !== expected) failures.push(`preview-missing: ${expected ? 'false alarm' : 'missed'} (${shows})`);
}
// A new page sliding in as a transition picture is painted above everything, also above a menu that is still open.
for (const [menu, expected] of [['<div style="position:fixed;top:0;left:0;width:300px;height:600px;background:#fff">Menü</div>', true], ['', false]]) {
  await page.setContent(`<!doctype html><style>main{view-transition-name:page;height:500px}::view-transition-old(page),::view-transition-old(root){display:none}
    ::view-transition-new(page){animation:400ms linear both slide}@keyframes slide{from{opacity:.4;transform:translateX(28px)}}</style>${menu}<main><h1>Alt</h1></main>`);
  await page.evaluate(holdTransitions);
  const { findings } = await filmMovement(page, () => page.evaluate(() => { document.startViewTransition(() => { document.querySelector('h1').textContent = 'Neu'; }); }), async (i) => `frame ${i}`);
  if (findings.some((f) => f.rule === 'pages-overlap') !== expected) failures.push(`pages-overlap over a menu: ${expected ? 'missed' : 'false alarm'} (${findings.map((f) => f.what).join('; ')})`);
}
// A fresh document: the transition of the case before may still be held there.
await page.goto('about:blank');
// A title only for screen readers beside the heading of the mail being written is no second page on screen.
await page.setContent('<style>main{animation:400ms linear both slide}@keyframes slide{from{opacity:.4}}</style><main><h1 style="position:absolute;width:1px;height:1px;overflow:hidden">Betreff</h1><div><h1>Überschrift der Mail</h1></div></main>');
const editing = await filmMovement(page, () => Promise.resolve(), async (i) => `frame ${i}`);
if (editing.findings.length) failures.push(`pages-overlap: false alarm on a title only for screen readers (${editing.findings[0].what})`);
// The picture of the other colour scheme shows the end of the switch, not a colour half way. The program allows no
// styles from outside (CSP), so the check cannot switch the transitions off with a style of its own.
await page.goto('about:blank');
await page.setContent(`<meta http-equiv="Content-Security-Policy" content="style-src 'nonce-a'"><style nonce="a">button{color:rgb(0,0,0);transition:color 5s}
  @media (prefers-color-scheme:dark){button{color:rgb(255,255,255)}}</style><button>Abbrechen</button>`);
await page.locator('button').evaluate((b) => getComputedStyle(b).color);
await switchScheme(page, 'dark');
const shown = await page.locator('button').evaluate((b) => getComputedStyle(b).color);
if (shown !== 'rgb(255, 255, 255)') failures.push(`colour scheme: photographed half way (${shown})`);
await page.emulateMedia({ colorScheme: 'light' });
// The administration switches its theme by script, and a browser without a screen may tell it late: the picture
// waits for that, and says so when it never happens.
for (const [script, expected] of [["m.addEventListener('change', () => setTimeout(() => document.documentElement.classList.toggle('dark', m.matches), 800))", true], ['', false]]) {
  await page.route('http://check.test/admin/', (route) => route.fulfill({ contentType: 'text/html', body: `<p>Konto</p><script>const m = matchMedia('(prefers-color-scheme: dark)');${script}</script>` }));
  await page.goto('http://check.test/admin/');
  const followed = await switchScheme(page, 'dark');
  if (followed !== expected || (expected && !await page.evaluate(() => document.documentElement.classList.contains('dark')))) failures.push(`theme: ${expected ? 'did not wait for it' : 'did not notice that it never switched'} (${followed})`);
  await page.emulateMedia({ colorScheme: 'light' });
  await page.unroute('http://check.test/admin/');
}
await browser.close();
assert.deepEqual(failures, []);
console.log(`rules: ${CASES.length} defects found, fixed versions quiet.`);

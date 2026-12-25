// usage: node rec.mjs setup | rec <variant> <engine> <device> <mode>
import { chromium } from './node_modules/playwright/index.mjs';
import { mkdirSync, renameSync } from 'node:fs';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { passkeyEinrichten, verwaltungsApi, mailJa } from './browser-hilfen.mjs';
import { TMP, BASE, ENGINES, SIZES, open, slow } from './common.mjs';
const [cmd, variant, engine = 'chromium', device = 'desktop', mode = 'light'] = process.argv.slice(2);
if (cmd === 'setup') {
  const browser = await chromium.launch();
  mailJa(browser);
  const ctx = await browser.newContext({ locale: 'de-DE', viewport: SIZES.desktop });
  const p = await ctx.newPage();
  await passkeyEinrichten(p, process.env.ADMIN_LINK);
  await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
  const { post } = await verwaltungsApi(ctx, BASE);
  const subjects = ['Praxis geschlossen am Brückentag', 'Unsere neuen Sprechzeiten ab Januar', 'Einladung zum Tag der offenen Tür',
    'Grippeschutz: jetzt Termin sichern', 'Frohe Feiertage aus der Beispielpraxis', 'Neu bei uns: Online-Rezept', 'Sommerurlaub und Vertretung',
    'Vorsorge-Wochen im März', 'Unser Team wächst', 'Parken vor der Praxis', 'Impfberatung am Mittwoch', 'Fragen zur Versichertenkarte'];
  for (const betreff of subjects) {
    await post('campaigns', { betreff, text: 'Guten Tag,\n\n' + betreff + '. Mehr dazu in der Praxis.\n\nFreundliche Grüße\nIhre Beispielpraxis',
      html: '<!doctype html><html lang="de"><body style="font-family:Arial;margin:0;padding:24px"><h1 style="color:#0054a3">' + betreff + '</h1><p>Guten Tag,</p><p>mehr dazu in der Praxis.</p><p>Freundliche Grüße<br>Ihre Beispielpraxis</p></body></html>' });
  }
  const picture = await p.screenshot({ clip: { x: 0, y: 0, width: 640, height: 480 } });
  for (const [filename, alt_text] of [['empfang.png', 'Empfang der Praxis'], ['team.png', 'Unser Team'], ['eingang.png', 'Eingang'], ['wartezimmer.png', 'Wartezimmer']])
    await post('media', { filename, alt_text, data: picture.toString('base64') });
  await post('tags', { name: 'Impfaktion' });
  await post('newsletter-groups', { name: 'Region Nord' });
  await ctx.storageState({ path: TMP + '/state.json' });
  await browser.close();
  console.log('setup done');
  process.exit(0);
}

// Without picture caching Firefox paints whole frames; with it the recorder catches unpainted tiles (also on 0.29.0).
// Playwright's own recorder leaves unpainted frames in Firefox, so Firefox runs with a window on a virtual screen
// (xvfb) and the screen itself is recorded: what a person would see.
const grab = engine === 'firefox' && !!process.env.DISPLAY;
const browser = await ENGINES[engine].launch(grab ? { headless: false } : {});
const phone = device === 'phone';
const out = TMP + '/video';
mkdirSync(out, { recursive: true });
const ctx = await open(browser, variant, engine, device, mode, grab ? {} : { recordVideo: { dir: out, size: SIZES[device] } });
await slow(ctx, 700);
// A dot where a click lands, so the viewer sees when something was pressed.
await ctx.addInitScript(() => addEventListener('pointerdown', (e) => {
  const d = document.body.appendChild(document.createElement('div'));
  d.style.cssText = 'position:fixed;z-index:9999;pointer-events:none;width:34px;height:34px;border-radius:50%;background:rgba(220,38,38,.45);border:2px solid #dc2626;left:' + (e.clientX - 17) + 'px;top:' + (e.clientY - 17) + 'px';
  setTimeout(() => d.remove(), 450);
}, true));
await ctx.addInitScript(() => {
  const RO = window.ResizeObserver;
  let last = [];
  window.ResizeObserver = class extends RO {
    constructor(cb) {
      super((es, o) => { for (const e of es) last.push(e.target.tagName + '.' + String(e.target.className).slice(0, 60) + ' ' + Math.round(e.contentRect.width) + 'x' + Math.round(e.contentRect.height)); last = last.slice(-6); cb(es, o); });
    }
  };
  addEventListener('error', (e) => console.log('RODEBUG ' + e.message + ' @' + location.pathname + ' ' + last.join(' ;; ')));
});
const p = await ctx.newPage();
const errors = [];
p.on('pageerror', (e) => errors.push(p.url() + ' ' + String(e)));
p.on('console', (m) => m.text().startsWith('RODEBUG') && console.log(m.text()));
const wait = (ms) => p.waitForTimeout(ms);
const go = async (area) => {
  const direct = p.locator('a[href="/admin' + area + '"]').filter({ visible: true }).first();
  if (phone && !(await direct.count())) { await p.getByRole('button', { name: /^(Menü|Navigation öffnen)/ }).click(); await wait(500); }
  await p.locator('a[href="/admin' + area + '"]').filter({ visible: true }).first().click();
};
const file = out + '/' + [variant, engine, device, mode, process.env.TRY].filter(Boolean).join('-') + '.webm';
let screen;
if (grab) {
  const at = await p.evaluate(() => ({ x: window.mozInnerScreenX, y: window.mozInnerScreenY, w: innerWidth, h: innerHeight }));
  screen = spawn('ffmpeg', ['-y', '-v', 'error', '-f', 'x11grab', '-draw_mouse', '0', '-framerate', '25', '-video_size', `${at.w}x${at.h}`,
    '-i', `${process.env.DISPLAY}+${Math.round(at.x)},${Math.round(at.y)}`, '-c:v', 'libx264', '-preset', 'ultrafast', '-crf', '16', '-pix_fmt', 'yuv420p', '-f', 'matroska', file],
    { stdio: ['pipe', 'inherit', 'inherit'] });
  console.log('screen', JSON.stringify(at));
}
await p.goto(BASE + '/admin/');
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
await wait(2000);
await go('/drafts'); await wait(2600);
await p.locator('main li a').filter({ visible: true }).first().click(); await wait(3600);
await go('/media'); await wait(2600);
await go('/audit-log'); await wait(2600);
await go('/newsletter'); await wait(2600);
await go('/reader-mails'); await wait(2600);
if (grab) {
  const done = once(screen, 'exit');
  screen.stdin.write('q');
  await done;
  await ctx.close();
} else {
  const video = p.video();
  await ctx.close();
  renameSync(await video.path(), file);
}
await browser.close();
console.log(variant, engine, device, mode, errors.length ? 'ERRORS ' + errors.join(' | ') : 'ok');
process.exit(0);

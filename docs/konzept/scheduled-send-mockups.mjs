// Mockups for the concept "send at a chosen time" (docs/konzept/scheduled-send.md). No product code: the built UI of a
// throwaway copy of frontend/ gets the proposed controls patched in, Playwright serves it without any server and fakes
// the API with invented data. Run from the repository root:
//   scripts/konzept-pdf.sh docs/konzept/scheduled-send.md /tmp/x.pdf   (once, installs Playwright into scripts/)
//   node docs/konzept/scheduled-send-mockups.mjs [frontend/node_modules to reuse]
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const root = resolve(import.meta.dirname, '../..');
const out = join(root, 'docs/bilder/scheduled-send');
const modules = resolve(process.argv[2] ?? join(root, 'frontend/node_modules'));
const work = mkdtempSync(join(tmpdir(), 'scheduled-send-'));
cpSync(join(root, 'frontend'), work, { recursive: true, filter: (p) => !/\/(node_modules|dist)$/.test(p) });
symlinkSync(modules, join(work, 'node_modules'));

function patch(file, from, to) {
  const path = join(work, 'src/verwaltung', file);
  const source = readFileSync(path, 'utf8');
  assert.ok(source.includes(from), `${file}: anchor missing: ${from}`);
  writeFileSync(path, source.replace(from, () => to));
}

// ---------------------------------------------------------------- Release bar: now or later
patch('DraftRelease.svelte', '  const steps = $derived([', `  let when = $state<'now' | 'later'>('now');
  let day = $state('2026-12-28');
  let time = $state('08:00');
  const target = $derived(new Date(\`\${day}T\${time}\`));
  const past = $derived(when === 'later' && !(target.getTime() > Date.now()));
  const spoken = $derived(Number.isNaN(target.getTime()) ? '' : \`\${target.toLocaleDateString('de-DE', { weekday: 'short', day: '2-digit', month: '2-digit' })}, \${time} Uhr\`);

  const steps = $derived([`);
patch('DraftRelease.svelte', '      <Button type="submit"', `      <fieldset class="m-0 flex flex-col gap-2 border-0 p-0" data-mark>
        <legend class="mb-1.5 p-0 text-sm font-medium">Wann versenden?</legend>
        <label class="flex min-h-6 items-center gap-2 text-sm"><input type="radio" name="when" value="now" bind:group={when} />Jetzt</label>
        <label class="flex min-h-6 items-center gap-2 text-sm"><input type="radio" name="when" value="later" bind:group={when} />Am … um … Uhr</label>
        {#if when === 'later'}
          <div class="grid grid-cols-[3fr_2fr] gap-2">
            <Input type="date" aria-label="Tag" bind:value={day} />
            <Input type="time" aria-label="Uhrzeit" bind:value={time} />
          </div>
          {#if past}<p class="m-0 text-sm text-destructive" role="alert">Diese Zeit ist schon vorbei. Bitte eine spätere wählen.</p>{/if}
        {/if}
      </fieldset>
      <Button type="submit"`);
patch('DraftRelease.svelte', 'code.trim().length !== 6}>{label}</Button>', `code.trim().length !== 6 || past}>{when === 'now' ? label : past ? 'Für später planen' : \`Für \${spoken} planen\`}</Button>`);
patch('DraftRelease.svelte', '<p class="m-0 text-xs text-muted-foreground">{after}</p>', `<p class="m-0 text-xs text-muted-foreground">{after}{when === 'later' ? ' Bis dahin können Sie die Zeit ändern oder die Planung abbrechen.' : ''}</p>`);

// ---------------------------------------------------------------- Page of a send: planned
patch('seiten/Versand.svelte', "  import Vorschau from '../Vorschau.svelte';", `  import Vorschau from '../Vorschau.svelte';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';`);
patch('seiten/Versand.svelte', '  let laeuft = $state(false);', `  let laeuft = $state(false);
  let dialog = $state<'time' | 'cancel' | null>(null);
  let when = $state<'now' | 'later'>('later');
  let day = $state('2026-12-28');
  let time = $state('08:00');`);
patch('seiten/Versand.svelte', '      <section class="rounded-xl border p-5" aria-labelledby="fortschritt">', `      {#if (b.versand as any).scheduled}
        <section class="rounded-xl border p-5" aria-labelledby="planned" data-mark>
          <h2 id="planned" class="m-0 text-base">Geplanter Versand</h2>
          <p class="m-0 mt-3 text-xl font-semibold">Montag, 28.12.2026 um 08:00 Uhr</p>
          <p class="m-0 mt-1 text-sm">Geht dann an {zahl(b.bericht.total)} Empfänger. Noch ist nichts verschickt.</p>
          <div class="mt-4 flex flex-wrap gap-2">
            <Button variant="outline" class="min-h-9" onclick={() => (dialog = 'time')}>Zeit ändern</Button>
            <Button variant="outline" class="min-h-9" onclick={() => (dialog = 'cancel')}>Planung abbrechen</Button>
          </div>
          <p class="m-0 mt-3 text-xs text-muted-foreground">Text oder Empfänger ändern? Planung abbrechen: Der Newsletter liegt dann wieder in den Entwürfen.</p>
          {#if b.versand.mailserver?.bezeichnung}<p class="m-0 mt-3 text-sm text-muted-foreground">Mailserver: {b.versand.mailserver.bezeichnung}</p>{/if}
        </section>
        <Dialog.Root open={dialog === 'time'} onOpenChange={(open) => !open && (dialog = null)}>
          <Dialog.Content class="sm:max-w-md">
            <Dialog.Header><Dialog.Title>Versandzeit ändern</Dialog.Title><Dialog.Description>{when === 'now' ? \`Geht sofort an alle \${zahl(b.bericht.total)} Empfänger, ohne neuen Code. Verschickte Mails lassen sich nicht zurückholen.\` : 'Text und Empfänger bleiben. Sie brauchen keinen neuen Code.'}</Dialog.Description></Dialog.Header>
            <div class="flex flex-col gap-2 text-sm">
              <label class="flex min-h-6 items-center gap-2"><input type="radio" value="now" bind:group={when} />Jetzt versenden</label>
              <label class="flex min-h-6 items-center gap-2"><input type="radio" value="later" bind:group={when} />Am … um … Uhr</label>
              <div class="grid grid-cols-[3fr_2fr] gap-2"><Input type="date" aria-label="Tag" bind:value={day} /><Input type="time" aria-label="Uhrzeit" bind:value={time} /></div>
            </div>
            <Dialog.Footer class="gap-2"><Button variant="outline" onclick={() => (dialog = null)}>Zurück</Button><Button>{when === 'now' ? \`Jetzt an \${zahl(b.bericht.total)} Empfänger versenden\` : 'Zeit speichern'}</Button></Dialog.Footer>
          </Dialog.Content>
        </Dialog.Root>
        <Dialog.Root open={dialog === 'cancel'} onOpenChange={(open) => !open && (dialog = null)}>
          <Dialog.Content class="sm:max-w-md">
            <Dialog.Header><Dialog.Title>Planung abbrechen?</Dialog.Title><Dialog.Description>Es wird nichts verschickt. Der Newsletter geht zurück in die Entwürfe. Zum erneuten Freigeben brauchen Sie eine neue Test-Mail.</Dialog.Description></Dialog.Header>
            <Dialog.Footer class="gap-2"><Button variant="outline" onclick={() => (dialog = null)}>Geplant lassen</Button><Button variant="destructive">Planung abbrechen</Button></Dialog.Footer>
          </Dialog.Content>
        </Dialog.Root>
      {:else}
      <section class="rounded-xl border p-5" aria-labelledby="fortschritt">`);
patch('seiten/Versand.svelte', '      {#if b.bericht.failed.length}', '      {/if}\n      {#if b.bericht.failed.length}');

patch('seiten/Versand.svelte', '      d = r.daten;\n', `      d = r.daten;
      const notice = (r.daten.versand as any).notice;
      if (notice === 'planned') meldung = { art: 'ok', text: 'Geplant. Der Newsletter geht am Montag, 28.12. um 08:00 Uhr an 128 Empfänger.' };
      if (notice === 'too-late') meldung = { art: 'fehler', text: 'Der Versand hat schon begonnen. Zeit ändern und Abbrechen gehen nicht mehr. Mit „Anhalten“ stoppen Sie den Rest.' };
`);
patch('seiten/Versand.svelte', '<div class="mb-4"><Meldung art={meldung.art}>', '<div class="mb-4" data-mark><Meldung art={meldung.art}>');
patch('seiten/Versaende.svelte', 'Was verschickt wurde oder gerade rausgeht, das Neueste zuerst.', 'Was geplant ist, gerade rausgeht oder verschickt wurde, das Neueste zuerst.');

execFileSync('npm', ['run', '--silent', 'build'], { cwd: work, stdio: ['ignore', 'ignore', 'inherit'] });

// ---------------------------------------------------------------- Invented data
const subject = 'Öffnungszeiten zwischen den Jahren';
const text = 'Guten Tag,\n\nzwischen den Jahren sind wir für Sie da:\n\nMontag, 28.12. und Dienstag, 29.12. von 8 bis 12 Uhr\nAb Montag, 4.1. wieder wie gewohnt\n\nIhre Beispielpraxis';
const html = `<div style="font-family:Arial,sans-serif;font-size:16px;line-height:1.5"><h2 style="color:#0054a3">${subject}</h2><p>Guten Tag,</p><p>zwischen den Jahren sind wir für Sie da:</p><p><b>Montag, 28.12. und Dienstag, 29.12.</b> von 8 bis 12 Uhr<br>Ab Montag, 4.1. wieder wie gewohnt</p><p>Ihre Beispielpraxis</p></div>`;
const server = { id: 1, bezeichnung: 'Praxis-Postfach', absender_name: 'Beispielpraxis', absender_adresse: 'praxis@example.test', standard: true };
const campaign = { id: 7, betreff: subject, angelegt: '2026-12-22T09:10:00Z', text, html, blocks: null, text_manual: false, getestet: true, revision: 'r1', saved: null, mailserver: server, pause_reason: null, tags: [], tags_label: null, buckets: { all: [], any: [], none: [] }, audience_sentence: null };
const report = { total: 128, sent: 0, pending: 128, skipped: 0, failed: [], wartet: null, outage: null, changed_at: null, sent_before_change: 0, release_pending: false };
const session = {
  benutzer: { id: 1, email: 'anna@example.test', name: 'Anna Beispiel', superadmin: false },
  rechte: ['kontakte.lesen', 'versand.lesen', 'versand.bearbeiten', 'versand.freigeben'],
  all_contacts: true, rechte_namen: [], csrf: 'x', superadmin: false,
  mandant: { id: 1, name: 'Beispielpraxis' }, mandanten: [{ id: 1, name: 'Beispielpraxis' }], paused: false, operator: false,
};
const fake = (path) => {
  if (path === 'session') return session;
  if (path === 'campaigns/7') return { versand: { ...campaign, status: 'draft', zustand: 'Entwurf', freigegeben: null, fertig: null }, bericht: report, hinweis: null, empfaenger_bei_freigabe: 128, without_proof: 0, excluded: [] };
  if (path === 'campaigns/8') return { versand: { ...campaign, id: 8, status: 'approved', scheduled: true, zustand: 'geplant', freigegeben: '2026-12-22T15:12:00Z', fertig: null }, bericht: report, hinweis: null, empfaenger_bei_freigabe: 128, without_proof: 0, excluded: [] };
  if (path === 'campaigns/9') { const planned = fake('campaigns/8'); return { ...planned, versand: { ...planned.versand, id: 9, notice: 'planned' } }; }
  if (path === 'campaigns/10') return { versand: { ...campaign, id: 10, status: 'sending', notice: 'too-late', zustand: 'wird verschickt', freigegeben: '2026-12-22T15:12:00Z', fertig: null }, bericht: { ...report, sent: 23, pending: 105 }, hinweis: null, empfaenger_bei_freigabe: 128, without_proof: 0, excluded: [] };
  if (path === 'campaigns/preview') return { betreff: subject, absender: 'Beispielpraxis <praxis@example.test>', text, hat_html: true, url: 'preview.html' };
  if (path === 'campaigns') return { versaende: [
    { id: 8, betreff: subject, status: 'approved', zustand: 'geplant für Mo., 28.12., 08:00', freigegeben: '2026-12-22T15:12:00Z', fertig: null, empfaenger: 128, zugestellt: 0, gescheitert: 0, offen: 128, tags: [], tags_label: null },
    { id: 5, betreff: 'Die Grippeimpfung ist da', status: 'done', zustand: 'fertig', freigegeben: '2026-11-30T07:00:00Z', fertig: '2026-11-30T07:04:00Z', empfaenger: 121, zugestellt: 121, gescheitert: 0, offen: 0, tags: [], tags_label: null },
  ] };
  if (path.startsWith('campaigns/tags')) return { tags: [], allowed: false, selection: { recipients: 128, tagged_without: 0 } };
  if (path === 'campaigns/text-edit') return { url: 'preview.html', texts: [], links: [] };
  if (path.endsWith('spam-check')) return { verdict: 'clean', label: 'Unauffällig', hints: [] };
  return {};
};

const browser = await chromium.launch();
const unknown = new Set();
const failures = new Set();
async function open(path, { phone, dark }) {
  const context = await browser.newContext({
    viewport: phone ? { width: 390, height: 844 } : { width: 1280, height: 800 },
    deviceScaleFactor: 2, isMobile: phone, hasTouch: phone,
    colorScheme: dark ? 'dark' : 'light', locale: 'de-DE', timezoneId: 'Europe/Berlin',
  });
  const page = await context.newPage();
  await page.clock.setFixedTime(new Date('2026-12-22T16:15:00+01:00'));
  await page.route('https://news.example.test/**', (route) => {
    const url = new URL(route.request().url());
    if (url.pathname.startsWith('/admin/api/')) {
      const key = url.pathname.slice('/admin/api/'.length);
      const body = fake(key);
      if (!Object.keys(body).length) unknown.add(key);
      return route.fulfill({ json: body });
    }
    if (url.pathname.endsWith('preview.html')) return route.fulfill({ contentType: 'text/html; charset=utf-8', body: html });
    // The two theme files come from the server: the same content for the default accent colour.
    if (url.pathname.endsWith('/theme.js')) return route.fulfill({ contentType: 'text/javascript', body: "document.documentElement.classList.toggle('dark',matchMedia('(prefers-color-scheme: dark)').matches)" });
    if (url.pathname === '/theme.css') return route.fulfill({ contentType: 'text/css', body: ':root{--akzent:#0054a3;--akzent-hover:#004382;--auf-akzent:#fff}@media (prefers-color-scheme:dark){:root{--akzent:#4d8cc4;--akzent-hover:#79a9d3;--auf-akzent:#0a1a2c}}' });
    const file = join(work, 'dist', url.pathname.replace(/^\/admin(?=\/(assets|icon)\/)/, ''));
    if (/\/(assets|icon)\//.test(url.pathname) && existsSync(file)) return route.fulfill({ path: file });
    return route.fulfill({ path: join(work, 'dist/verwaltung.html') });
  });
  page.on('pageerror', (e) => failures.add(`${path}: ${e.stack}`));
  await page.goto(`https://news.example.test${path}`);
  await page.locator('h1').first().waitFor({ timeout: 10000 });
  return page;
}

rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
// Orange frame around what is new; concept pictures only.
const mark = (page) => page.addStyleTag({ content: '[data-mark]{outline:3px solid #f97316!important;outline-offset:5px;border-radius:8px}section[data-mark]{outline-offset:-4px;border-radius:12px}' });
const attempt = async (name, step) => { try { await step(); } catch (e) { failures.add(`${name}: ${e.message.split('\n').slice(0, 4).join(' ')}`); } };
const shot = async (page, name) => {
  await page.waitForTimeout(900); // preview debounce and dialog animation
  // Headless Chromium writes native date and time fields the American way; show them as on a German device.
  await page.evaluate(() => {
    for (const field of document.querySelectorAll('input[type=date], input[type=time]')) {
      const value = field.type === 'date' ? field.value.split('-').reverse().join('.') : field.value;
      field.type = 'text';
      field.value = value;
    }
  });
  await page.screenshot({ path: join(out, `${name}.png`) });
  await page.context().close();
};
for (const phone of [false, true]) for (const dark of [false, true]) {
  const suffix = `${phone ? 'phone' : 'desktop'}-${dark ? 'dark' : 'light'}`;
  const release = async (name, date) => {
    const page = await open('/admin/drafts/7', { phone, dark });
    page.setDefaultTimeout(10000);
    await page.locator('#code').fill('482913');
    await page.getByLabel('Am … um … Uhr').check();
    if (date) await page.getByLabel('Tag', { exact: true }).fill(date);
    await mark(page);
    await page.locator('.draft-release').evaluate((e) => e.scrollIntoView({ block: 'end' }));
    await shot(page, `${name}-${suffix}`);
  };
  await attempt(`release-${suffix}`, () => release('release', null));
  await attempt(`past-${suffix}`, () => release('past', '2026-12-21'));
  for (const [name, button] of [['planned', null], ['change', 'Zeit ändern'], ['cancel', 'Planung abbrechen']]) await attempt(`${name}-${suffix}`, async () => {
    const page = await open('/admin/campaigns/8', { phone, dark });
    await mark(page);
    if (button) await page.getByRole('button', { name: button }).click({ timeout: 10000 });
    else await page.locator('[data-mark]').evaluate((e) => e.scrollIntoView({ block: 'center' }), null, { timeout: 10000 });
    await shot(page, `${name}-${suffix}`);
  });
  await attempt(`change-now-${suffix}`, async () => {
    const page = await open('/admin/campaigns/8', { phone, dark });
    await page.getByRole('button', { name: 'Zeit ändern' }).click({ timeout: 10000 });
    await page.getByRole('radio', { name: 'Jetzt versenden' }).check({ timeout: 10000 });
    await shot(page, `change-now-${suffix}`);
  });
  for (const [name, id] of [['confirmed', 9], ['too-late', 10]]) await attempt(`${name}-${suffix}`, async () => {
    const page = await open(`/admin/campaigns/${id}`, { phone, dark });
    await page.getByText(id === 9 ? 'Geplant. Der Newsletter' : 'Der Versand hat schon begonnen').waitFor({ timeout: 10000 });
    await mark(page);
    await shot(page, `${name}-${suffix}`);
  });
  await attempt(`list-${suffix}`, async () => {
    const list = await open('/admin/campaigns', { phone, dark });
    await list.getByText('geplant für').first().evaluate((e) => e.setAttribute('data-mark', ''), null, { timeout: 10000 });
    await mark(list);
    await shot(list, `list-${suffix}`);
  });
}
await browser.close();
rmSync(work, { recursive: true, force: true });
// Committed pictures stay small (repository rule): WebP instead of PNG.
for (const name of readdirSync(out).filter((f) => f.endsWith('.png'))) {
  execFileSync('cwebp', ['-quiet', '-q', '80', join(out, name), '-o', join(out, name.replace(/png$/, 'webp'))]);
  rmSync(join(out, name));
}
console.log('unknown requests:', [...unknown].join(', ') || 'none');
assert.equal(failures.size, 0, [...failures].join('\n'));

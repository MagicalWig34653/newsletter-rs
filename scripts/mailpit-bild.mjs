// Die Mail an EMPFAENGER mit BETREFF-TEIL in der Mailpit-Oberfläche als Bild (hell und dunkel).
// Aufruf: node scripts/mailpit-bild.mjs API PRAEFIX EMPFAENGER BETREFF-TEIL -> PRAEFIX-hell.png, PRAEFIX-dunkel.png
// Nur gegen den eigenen Test-Mailserver; die Adressen sind erfunden (example.test).
import { chromium } from './node_modules/playwright/index.mjs';

const [api, praefix, an, betreff] = process.argv.slice(2);
if (!api || !praefix || !an || !betreff) throw new Error('Aufruf: API PRAEFIX EMPFAENGER BETREFF-TEIL');
const q = encodeURIComponent(`to:"${an}"`);
const suche = await (await fetch(`${api}/api/v1/search?query=${q}`)).json();
const m = suche.messages?.find((x) => x.Subject.includes(betreff));
if (!m) throw new Error(`keine Mail „${betreff}“ an ${an}`);
const browser = await chromium.launch();
for (const [name, schema] of [['hell', 'light'], ['dunkel', 'dark']]) {
  const ctx = await browser.newContext({ viewport: { width: 1100, height: 760 }, colorScheme: schema, locale: 'de-DE' });
  // Mailpit merkt sich das Farbschema im Browser; „auto“ folgt dem System.
  await ctx.addInitScript((s) => { try { localStorage.setItem('theme', s); } catch { /* ohne */ } }, schema === 'dark' ? 'dark' : 'light');
  const p = await ctx.newPage();
  await p.goto(`${api}/view/${m.ID}`);
  await p.waitForLoadState('networkidle');
  await p.screenshot({ path: `${praefix}-${name}.png` });
  await ctx.close();
}
await browser.close();
console.log(`Mailpit-Bild: ${praefix}-{hell,dunkel}.png (${m.Subject})`);

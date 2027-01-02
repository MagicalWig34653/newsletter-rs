// Sums up the parts of one click-through: report.json (becomes docs/releases/ui-check/vX.Y.Z.json after the review),
// report.md for reading, and contact sheets for the reviewer (ImageMagick `montage`, when installed).
// Usage: node e2e/ui-check/report.mjs <output-dir> <part-dir> [<part-dir> …]
import { cpSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { execFile, execFileSync, spawnSync } from 'node:child_process';
import { availableParallelism } from 'node:os';
import path from 'node:path';
import { createHash } from 'node:crypto';
import { planSheets } from './sheets.mjs';

const [out, ...parts] = process.argv.slice(2);
if (!out || !parts.length) throw new Error('usage: report.mjs <output-dir> <part-dir> [...]');
mkdirSync(`${out}/images`, { recursive: true });

const rev = process.env.SOURCE_REV || 'HEAD';
const source = Object.fromEntries(['frontend', 'src'].map((p) => [p, execFileSync('git', ['rev-parse', `${rev}:${p}`], { encoding: 'utf8' }).trim()]));
const browsers = {}, widths = new Set(), schemes = new Set(), pages = new Set(), dialogs = new Set(), notChecked = new Set(), merged = new Map(), ran = new Set(), seedMissed = new Set(), failed = new Set();
const counts = { states: 0, clicks: 0, images: 0, movements: 0, frames: 0, mails: 0 };
for (const dir of parts) {
  const files = readdirSync(dir).filter((f) => /^findings-.*\.json$/.test(f));
  if (!files.length) failed.add(`a part of the run left no result: ${path.basename(dir)}`);
  for (const file of files) {
    const data = JSON.parse(readFileSync(path.join(dir, file), 'utf8'));
    Object.assign(browsers, data.browsers);
    data.widths.forEach((w) => widths.add(w));
    data.schemes.forEach((s) => schemes.add(s));
    data.counts.pages.forEach((p) => pages.add(p));
    data.counts.dialogs.forEach((d) => dialogs.add(d));
    for (const key of Object.keys(counts)) counts[key] += data.counts[key] ?? 0;
    data.notChecked.forEach((n) => notChecked.add(n));
    data.parts.forEach((p) => ran.add(p));
    data.seedMissed.forEach((m) => seedMissed.add(m));
    data.failed.forEach((f) => failed.add(f));
    for (const f of data.findings) {
      // Contrast is one defect per kind of element, not one per word in it.
      const key = [f.rule, f.page, f.what.replace(/\d+/g, '#'), f.el ?? '', f.rule === 'low-contrast' ? '' : (f.text ?? '').replace(/\d+/g, '#')].join('|');
      const known = merged.get(key);
      if (known) known.seen.push(...f.seen.filter((s) => !known.seen.includes(s)));
      else merged.set(key, { ...f });
    }
  }
  cpSync(dir, `${out}/images`, { recursive: true, filter: (f) => !f.endsWith('.json') });
}
const findings = [...merged.values()].sort((a, b) => a.rule.localeCompare(b.rule) || a.page.localeCompare(b.page))
  .map((f, i) => ({ ...f, id: `F${String(i + 1).padStart(3, '0')}`, status: 'open', reason: '' }));

const report = {
  source, browsers, widths: [...widths].sort((a, b) => a - b), schemes: [...schemes],
  counts: { pages: pages.size, dialogs: dialogs.size, ...counts },
  pages: [...pages], dialogs: [...dialogs].sort(), parts: [...ran].sort(), seedMissed: [...seedMissed].sort(), failed: [...failed].sort(),
  notChecked: [...notChecked].sort(), findings,
  reviewer: null,
};

// Contact sheets (see sheets.mjs): every picture at its own width.
const montage = ['montage', 'magick'].find((c) => spawnSync(c, ['-version']).status === 0);
if (montage) {
  mkdirSync(`${out}/sheets`, { recursive: true });
  const pictures = [];
  for (const browser of Object.keys(browsers)) {
    for (const width of report.widths) {
      let files = [];
      try { files = readdirSync(`${out}/images/${browser}/${width}`); } catch { continue; }
      for (const file of files.sort()) {
        const hash = createHash('sha256').update(readFileSync(`${out}/images/${browser}/${width}/${file}`)).digest('hex');
        pictures.push({ browser, width, file, hash });
      }
    }
  }
  const sheets = planSheets(pictures);
  // One sheet per core; each takes a fraction of a second, but there are thousands.
  const problems = new Map(), queue = [...sheets];
  await Promise.all(Array.from({ length: availableParallelism() }, async () => {
    for (let sheet; (sheet = queue.shift());) {
      const { name, columns, geometry, tiles } = sheet;
      const inputs = tiles.flatMap((t) => ['-label', `${t.browser} ${t.width}px`, `${out}/images/${t.browser}/${t.width}/${t.file}`]);
      const args = [...(montage === 'magick' ? ['montage'] : []), ...inputs, '-tile', `${columns}x`, '-geometry', geometry, '-pointsize', '24', `${out}/sheets/${name}.jpg`];
      await new Promise((done) => execFile(montage, args, { env: { ...process.env, MAGICK_THREAD_LIMIT: '1' } }, (error, _, stderr) => {
        if (error) problems.set(name, `sheet ${name}: ${(stderr || error.message).slice(0, 100)}`);
        done();
      }));
    }
  }));
  for (const { name } of sheets) if (problems.has(name)) report.notChecked.push(problems.get(name));
  report.counts.sheets = sheets.length;
  console.log(`${sheets.length} contact sheets in ${out}/sheets`);
}
writeFileSync(`${out}/report.json`, `${JSON.stringify(report, null, 1)}\n`);

const rules = [...new Set(findings.map((f) => f.rule))];
const cell = (s) => String(s ?? '').replace(/\|/g, '/').replace(/\n/g, ' ').slice(0, 110);
writeFileSync(`${out}/report.md`, [
  '# Durchklick-Prüfung', '',
  `Browser: ${Object.entries(browsers).map(([b, v]) => `${b} ${v}`).join(', ')} · Breiten: ${report.widths.join(', ')} · ${report.schemes.join(', ')}`,
  `Geprüft: ${pages.size} Seiten, ${dialogs.size} Dialoge, ${counts.clicks} Klicks, ${counts.states} Zustände, ${counts.movements} Bewegungen (${counts.frames} Zwischenbilder), ${counts.images} Bilder.`,
  '', 'Zwischenbilder eines Seitenwechsels sind nur in Chromium getreu: Firefox und WebKit fotografieren dabei nur den alten oder den neuen Stand. Gemessen wird die Bewegung in allen drei.',
  '', `## Befunde (${findings.length})`, '',
  ...rules.flatMap((rule) => [`### ${rule} (${findings.filter((f) => f.rule === rule).length})`, '', '| Nr. | Seite | Befund | Wo gesehen | Bild |', '|---|---|---|---|---|',
    ...findings.filter((f) => f.rule === rule).map((f) => `| ${f.id} | ${cell(f.page)} | ${cell(`${f.what}${f.text ? ` („${f.text}“)` : ''}`)} | ${cell(f.seen.slice(0, 3).join(', '))}${f.seen.length > 3 ? ` +${f.seen.length - 3}` : ''} | ${f.image ? `images/${f.image}` : ''} |`), '']),
  ...(report.seedMissed.length ? ['## Testdaten fehlen (Release wird abgelehnt)', '', ...report.seedMissed.map((n) => `- ${n}`), ''] : []),
  ...(report.failed.length ? ['## Ausgefallen (Release wird abgelehnt)', '', ...report.failed.map((n) => `- ${n}`), ''] : []),
  '## Nicht geprüft', '', ...(report.notChecked.length ? report.notChecked.map((n) => `- ${n}`) : ['- (nichts gemeldet)']), '',
].join('\n'));

console.log(`report: ${findings.length} findings, ${counts.images} pictures, ${report.notChecked.length} not checked`);

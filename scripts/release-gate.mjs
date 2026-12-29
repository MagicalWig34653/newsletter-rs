// Release condition (card CDB61E53): a version is only built and published with a click-through report of exactly
// this interface, looked at by someone else than its builder, with no open finding.
// Usage: node scripts/release-gate.mjs v1.2.3 [revision]
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';

const [tag, revision = 'HEAD'] = process.argv.slice(2);
const file = `docs/releases/ui-check/${tag}.json`;
const fail = (problems) => {
  console.error(`Release ${tag ?? '?'} refused:\n${problems.map((p) => `  - ${p}`).join('\n')}\nHow to make the report: docs/releases/ui-check/README.md`);
  process.exit(1);
};
if (!/^v\d+\.\d+\.\d+/.test(tag ?? '')) fail(['give the version as vX.Y.Z']);

let report;
try {
  report = JSON.parse(readFileSync(file, 'utf8'));
} catch (e) {
  fail([`no click-through report: ${file} (${e.code ?? e.message})`]);
}

const problems = [];
for (const part of ['frontend', 'src']) {
  const tree = execFileSync('git', ['rev-parse', `${revision}:${part}`], { encoding: 'utf8' }).trim();
  if (report.source?.[part] !== tree) problems.push(`${part} changed since the report was made`);
}
for (const browser of ['chromium', 'firefox', 'webkit']) if (!report.browsers?.[browser]) problems.push(`not checked in ${browser}`);
for (const width of [390, 768, 1024, 1440, 1920]) if (!report.widths?.includes(width)) problems.push(`not checked at ${width}px`);
for (const scheme of ['light', 'dark']) if (!report.schemes?.includes(scheme)) problems.push(`not checked in ${scheme}`);
for (const count of ['pages', 'dialogs', 'images', 'mails', 'sheets']) if (!(report.counts?.[count] > 0)) problems.push(`no ${count} counted`);
// A part is one browser at one width; browsers and widths counted apart would hide a missing combination.
const parts = ['chromium', 'firefox', 'webkit'].flatMap((b) => [390, 768, 1024, 1440, 1920].map((w) => `${b}/${w}`)).filter((p) => !report.parts?.includes(p));
if (parts.length) problems.push(`parts did not run: ${parts.join(', ')}`);
if (!Array.isArray(report.seedMissed) || report.seedMissed.length) problems.push(`test data is missing, its pages and lists stayed empty: ${report.seedMissed?.join(' | ') ?? 'not reported'}`);
if (!Array.isArray(report.failed) || report.failed.length) problems.push(`steps of the run could not run: ${report.failed?.slice(0, 10).join(' | ') ?? 'not reported'}`);
if (!Array.isArray(report.notChecked)) problems.push('notChecked (what was left out) is missing');
if (!Array.isArray(report.findings)) problems.push('findings are missing');
const open = (report.findings ?? []).filter((f) => !['false_alarm', 'accepted'].includes(f.status) || !f.reason?.trim());
if (open.length) problems.push(`${open.length} finding(s) open or dismissed without a reason: ${open.slice(0, 10).map((f) => f.id).join(', ')}`);
// Only Lino may dismiss a critical notice without red (card E0F04C3A): `lino_decision` names the date and what was said.
const unred = (report.findings ?? []).filter((f) => f.rule === 'critical-not-red' && ['false_alarm', 'accepted'].includes(f.status) && !f.lino_decision?.trim());
if (unred.length) problems.push(`critical notice without red, dismissed without a decision of Lino (lino_decision): ${unred.map((f) => f.id).join(', ')}`);
const reviewer = report.reviewer;
if (!reviewer?.name || !(reviewer.sheetsViewed > 0)) problems.push('no reviewer looked at the pictures');
else if (reviewer.sheetsViewed < report.counts?.sheets) problems.push(`the reviewer saw ${reviewer.sheetsViewed} of ${report.counts.sheets} contact sheets`);
else if (!reviewer.builder || reviewer.name === reviewer.builder) problems.push('the reviewer has to be another one than the builder');

if (problems.length) fail(problems);
console.log(`Release ${tag}: click-through report complete (${report.counts.images} pictures, reviewed by ${reviewer.name}).`);

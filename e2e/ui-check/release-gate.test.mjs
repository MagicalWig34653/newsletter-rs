// A release is refused without a complete, reviewed click-through report of exactly this state.
// Run: node --test e2e/ui-check/release-gate.test.mjs  (needs only Node and git)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync, spawnSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const gate = path.join(path.dirname(fileURLToPath(import.meta.url)), '../../scripts/release-gate.mjs');

function repository() {
  const dir = mkdtempSync(path.join(tmpdir(), 'gate-'));
  const git = (...args) => execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.test', ...args], { cwd: dir, encoding: 'utf8' }).trim();
  git('init', '-q');
  for (const part of ['frontend', 'src']) { mkdirSync(path.join(dir, part)); writeFileSync(path.join(dir, part, 'file'), part); }
  git('add', 'frontend', 'src');
  git('commit', '-qm', 'state');
  return { dir, git, source: { frontend: git('rev-parse', 'HEAD:frontend'), src: git('rev-parse', 'HEAD:src') } };
}

const complete = (source) => ({
  source, browsers: { chromium: '1', firefox: '1', webkit: '1' }, widths: [390, 768, 1024, 1440, 1920], schemes: ['light', 'dark'],
  counts: { pages: 26, dialogs: 12, images: 900, mails: 4, sheets: 300 }, notChecked: ['account: passkey needs a device'],
  parts: ['chromium', 'firefox', 'webkit'].flatMap((b) => [390, 768, 1024, 1440, 1920].map((w) => `${b}/${w}`)), seedMissed: [], failed: [],
  findings: [{ id: 'F001', status: 'false_alarm', reason: 'the tick sits on a green ring' }],
  reviewer: { name: 'review agent', builder: 'build agent', sheetsViewed: 300 },
});

function run(report, change = () => {}) {
  const repo = repository();
  try {
    if (report) {
      const data = report(repo.source);
      mkdirSync(path.join(repo.dir, 'docs/releases/ui-check'), { recursive: true });
      writeFileSync(path.join(repo.dir, 'docs/releases/ui-check/v2.0.0.json'), JSON.stringify(data));
    }
    change(repo);
    return spawnSync('node', [gate, 'v2.0.0'], { cwd: repo.dir, encoding: 'utf8' });
  } finally {
    rmSync(repo.dir, { recursive: true, force: true });
  }
}

const refused = (result, reason) => {
  assert.equal(result.status, 1, `accepted, although: ${reason} (${result.stdout}${result.stderr})`);
  assert.match(result.stderr, reason);
};

test('a complete report of this state passes', () => {
  const result = run(complete);
  assert.equal(result.status, 0, result.stderr);
});
test('no report, no release', () => refused(run(null), /no click-through report/));
test('a changed interface needs a new report', () => refused(run(complete, ({ dir, git }) => {
  writeFileSync(path.join(dir, 'frontend/file'), 'changed');
  git('commit', '-qam', 'later change');
}), /frontend changed/));
test('a missing browser is refused', () => refused(run((s) => ({ ...complete(s), browsers: { chromium: '1', webkit: '1' } })), /firefox/));
test('a missing width is refused', () => refused(run((s) => ({ ...complete(s), widths: [1440] })), /390/));
test('a missing colour scheme is refused', () => refused(run((s) => ({ ...complete(s), schemes: ['light'] })), /dark/));
test('open findings are refused', () => refused(run((s) => ({ ...complete(s), findings: [{ id: 'F001', status: 'open' }] })), /F001/));
test('a dismissed finding needs a reason', () => refused(run((s) => ({ ...complete(s), findings: [{ id: 'F001', status: 'accepted', reason: ' ' }] })), /F001/));
test('nobody looked at the pictures', () => refused(run((s) => ({ ...complete(s), reviewer: null })), /reviewer/));
test('the builder cannot review', () => refused(run((s) => ({ ...complete(s), reviewer: { name: 'a', builder: 'a', sheetsViewed: 300 } })), /another/));
test('the list of unchecked things is required', () => refused(run((s) => ({ ...complete(s), notChecked: undefined })), /notChecked/));
test('an empty run is refused', () => refused(run((s) => ({ ...complete(s), counts: { pages: 0, dialogs: 0, images: 0 } })), /pages/));
test('missing test data is refused', () => refused(run((s) => ({ ...complete(s), seedMissed: ['mail servers: 422'] })), /test data/));
test('a part that did not run is refused', () => refused(run((s) => ({ ...complete(s), parts: complete(s).parts.filter((p) => p !== 'firefox/390') })), /firefox\/390/));
test('a run without any mail is refused', () => refused(run((s) => ({ ...complete(s), counts: { ...complete(s).counts, mails: 0 } })), /mails/));
test('a step that could not run is refused', () => refused(run((s) => ({ ...complete(s), failed: ['webkit 390px flow "drafts-selected": Timeout'] })), /could not run/));
test('every contact sheet has to be looked at', () => refused(run((s) => ({ ...complete(s), reviewer: { name: 'r', builder: 'b', sheetsViewed: 1 } })), /1 of 300/));
// Card E0F04C3A: a critical notice without red was once dismissed as intended, and the colour Lino had asked for was lost.
const notRed = { id: 'F017', rule: 'critical-not-red', status: 'accepted', reason: 'a draft is grey' };
test('a critical notice without red cannot be dismissed by the reviewer', () => {
  for (const status of ['accepted', 'false_alarm']) refused(run((s) => ({ ...complete(s), findings: [{ ...notRed, status }] })), /F017.*Lino/s);
});
test('a critical notice without red passes with a decision of Lino', () => {
  const result = run((s) => ({ ...complete(s), findings: [{ ...notRed, lino_decision: '2027-01-04: grey is fine here' }] }));
  assert.equal(result.status, 0, result.stderr);
});

#!/usr/bin/env python3
"""Tests for the selection of the three test levels (scripts/test_level.py). No Docker, no build."""
from pathlib import Path
import re
import sys
import unittest

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_level as tl  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent


def workflow(name):
    return (ROOT / '.github/workflows' / name).read_text()


class Selection(unittest.TestCase):
    def level(self, *paths, **kw):
        return tl.select(list(paths), **kw)['level']

    def test_docs_only(self):
        for paths in (['docs/ci.md'], ['docs/entscheidungen.md', 'CLAUDE.md'], ['docs/bilder/a/b.webp']):
            got = tl.select(paths)
            self.assertEqual(got['level'], 'docs', paths)
            self.assertEqual(got['jobs'], ['docs', 'gitleaks'], paths)
            self.assertEqual(got['e2e'], [], paths)

    def test_small_change_runs_only_its_area(self):
        got = tl.select(['frontend/src/verwaltung/OverviewChart.svelte', 'docs/entscheidungen.md'])
        self.assertEqual((got['level'], got['areas']), ('small', ['overview']))
        self.assertEqual(got['jobs'], ['docs', 'gitleaks', 'test', 'e2e'])
        self.assertEqual(got['e2e'], [{'name': 'overview', 'area': 'overview'}])
        self.assertEqual(tl.select(['e2e/reader-symbol.mjs', 'e2e/templates.mjs'])['areas'], ['symbol', 'templates'])

    def test_small_changes_without_browser_suite(self):
        self.assertEqual(tl.select(['CHANGELOG.md'])['jobs'], ['docs', 'gitleaks', 'test'])
        # Operator texts are compared with the code and checked by the script tests.
        for path in ('docs/HANDBUCH.md', 'docs/BETRIEB.md', 'docs/deploy-anleitung.md'):
            got = tl.select([path])
            self.assertEqual((got['level'], got['jobs']), ('small', ['docs', 'gitleaks', 'test', 'scripts']), path)
        got = tl.select(['site/index.html'])
        self.assertEqual((got['level'], got['jobs']), ('small', ['docs', 'gitleaks', 'site']))

    def test_every_risk_area_is_full(self):
        risk = {
            'sign-in': 'src/anmeldung.rs',
            'rights': 'src/permissions.rs',
            'secrets': 'src/oauth.rs',
            'encryption': 'src/encryption.rs',
            'migration': 'migrations/0001_init.sql',
            'deleting': 'src/removal.rs',
            'mail sending': 'src/versand.rs',
            'mail server': 'src/mailer.rs',
            'php sdk': 'sdk/php/src/Client.php',
            'php sdk text (shipped in the download)': 'sdk/php/README.md',
            'update': 'deploy/swarm/update.sh',
            'deploy text': 'deploy/branch/README.md',
            'image': 'Dockerfile',
            'CI file': '.github/workflows/ci.yml',
            'test tool': 'scripts/test_level.py',
            'end-to-end runner': 'scripts/e2e.sh',
            'dependency': 'Cargo.lock',
            'web dependency': 'frontend/package-lock.json',
            'shared core': 'src/store.rs',
            'shared interface': 'frontend/src/verwaltung/Shell.svelte',
            'unknown file': 'somewhere/new.thing',
        }
        for why, path in risk.items():
            got = tl.select([path])
            self.assertEqual(got['level'], 'full', f'{why}: {path}')
            self.assertEqual(got['jobs'], ['docs', 'gitleaks', 'test', 'scripts', 'e2e', 'site'], why)
            self.assertEqual([item['name'] for item in got['e2e']], list(tl.PARTS), why)

    def test_one_risky_file_makes_the_whole_change_full(self):
        self.assertEqual(self.level('frontend/src/verwaltung/OverviewChart.svelte', 'docs/ci.md', 'Cargo.lock'), 'full')

    def test_forced_and_unreadable_changes_are_full(self):
        self.assertEqual(self.level('docs/ci.md', force=True), 'full')
        self.assertEqual(self.level(), 'full')
        self.assertEqual(tl.changed_paths('workflow_dispatch', {}, 'refs/heads/main'), [])
        self.assertEqual(tl.changed_paths('push', {'before': '0' * 40, 'after': 'HEAD'}, 'refs/heads/main'), [])


class Interface(unittest.TestCase):
    """Pages of the administration run their own browser suites (card DCDF05FC); file lists of PRs 387 and 407."""

    UI = 'frontend/src/verwaltung/'
    PR_387 = ['CHANGELOG.md', 'docs/entscheidungen.md', 'e2e/mail-editor.mjs', 'e2e/media.mjs', 'e2e/signup-mails.mjs',
              UI + 'api.svelte.ts', UI + 'leave-guard.ts', UI + 'mail-editor/ImageSettings.svelte', UI + 'mail-editor/MailEditor.svelte',
              UI + 'seiten/DraftEditor.svelte', UI + 'seiten/MediumDetail.svelte', UI + 'seiten/SignupMail.svelte',
              UI + 'settings/AdminAppearance.svelte', UI + 'settings/form.svelte.ts', UI + 'verwaltung.css']
    PR_407 = ['docs/entscheidungen.md', 'e2e/ui-fixes.mjs', 'frontend/src/lib/components/ui/button/button.svelte',
              UI + 'MediaUpload.svelte', UI + 'seiten/SenderDetail.svelte', UI + 'settings/AdminAppearance.svelte',
              UI + 'tokens.css', UI + 'verwaltung.css', 'src/oauth.css']

    def small(self, paths, areas):
        got = tl.select(paths)
        self.assertEqual((got['level'], got['areas']), ('small', sorted(areas)), paths)
        self.assertEqual([item['area'] for item in got['e2e']], sorted(set(areas) - {'changelog'}), paths)

    def test_one_page_runs_only_its_suites(self):
        self.small([self.UI + 'seiten/Media.svelte'], ['media'])
        self.small([self.UI + 'seiten/AuditLog.svelte'], ['audit'])
        self.small([self.UI + 'seiten/Uebersicht.svelte'], ['overview'])

    def test_colour_files_run_layout_and_ui_fixes(self):
        for path in (self.UI + 'tokens.css', self.UI + 'verwaltung.css', 'src/oauth.css',
                     'frontend/src/lib/components/ui/button/button.svelte'):
            self.small([path], ['layout', 'ui-fixes'])

    def test_pr_407_is_small(self):
        self.small(self.PR_407, ['layout', 'mail-check', 'mail-editor', 'mail-servers', 'media', 'settings', 'ui-fixes'])

    def test_pr_387_is_full_because_of_the_shared_api_only(self):
        self.assertEqual(tl.select(self.PR_387)['level'], 'full')
        self.small([p for p in self.PR_387 if p != self.UI + 'api.svelte.ts'],
                   ['assign', 'changelog', 'draft-editor', 'draft-selection', 'drafts', 'editability', 'layout',
                    'mail-editor', 'media', 'schedule', 'settings', 'signup-mails', 'templates', 'text-edit', 'ui-fixes'])

    # What a mapped file can delete, publish, restore or hand over, and the suite that clicks it.
    ACTION = r'/delete`|/publish`|/restore`|versions/restore|<(?:DeleteDrafts|Assign|SaveTemplate|DraftRelease|DraftVersions|VersionHistory|ConfirmDialog)\b'
    CLICKED_BY = {
        'seiten/DraftEditor.svelte': {'<DeleteDrafts': 'draft-selection', '<Assign': 'assign', '<DraftRelease': 'drafts',
                                      '<SaveTemplate': 'templates', '<DraftVersions': 'mail-editor'},
        'seiten/Uebersicht.svelte': {'<ConfirmDialog': 'overview'},
        'seiten/Forms.svelte': {'/delete`': 'tags', '/publish`': 'tags', '<Assign': 'assign'},
        'seiten/Tags.svelte': {'/delete`': 'tags', '<Assign': 'assign'},
        'seiten/Templates.svelte': {'/delete`': 'templates'},
        'seiten/MediumDetail.svelte': {'/delete`': 'media', '/restore`': 'media'},
        'seiten/SignupMail.svelte': {'/publish`': 'signup-mails', '/restore`': 'signup-mails',
                                     '<VersionHistory': 'signup-mails'},
        'mail-editor/DraftVersions.svelte': {'versions/restore': 'mail-editor', '<VersionHistory': 'mail-editor'},
        'settings/AdminAppearance.svelte': {'<ConfirmDialog': 'settings'},
        'settings/Branding.svelte': {'<ConfirmDialog': 'settings'},
        'RejectionBreakdown.svelte': {'<ConfirmDialog': 'protection'},
    }

    def test_every_action_of_a_mapped_file_runs_the_suite_that_clicks_it(self):
        for path, areas in tl.INTERFACE.items():
            name = path.removeprefix(self.UI)
            expected = self.CLICKED_BY.get(name, {})
            self.assertEqual(set(re.findall(self.ACTION, (ROOT / path).read_text())), set(expected), name)
            self.assertLessEqual(set(expected.values()), set(areas.split()), name)

    def test_the_editor_of_the_form_html_runs_its_suite(self):
        for path in ('FormTemplateEditor.svelte', 'form-template.ts'):
            self.small([self.UI + path], ['form-template'])
        self.small(['e2e/form-template.mjs'], ['form-template'])

    def test_shared_parts_run_the_suites_of_their_pages(self):
        for path, area in (('seiten/DraftEditor.svelte', 'editability'),  # resume a paused send
                           ('seiten/DraftEditor.svelte', 'text-edit'),
                           ('mail-editor/VersionHistory.svelte', 'mail-editor'),
                           ('Envelope.svelte', 'drafts')):
            self.assertIn(area, tl.select([self.UI + path])['areas'], path)

    def test_sign_in_rights_deleting_sending_and_shared_interface_stay_full(self):
        for path in ('Anmelden.svelte', 'Einrichten.svelte', 'Bestaetigung.svelte', 'NeuesPasswort.svelte',
                     'passkey.ts', 'seiten/Konto.svelte', 'seiten/KontoAnmeldung.svelte', 'seiten/Roles.svelte',
                     'seiten/Person.svelte', 'seiten/Personen.svelte', 'seiten/Benutzerliste.svelte', 'Assign.svelte',
                     'settings/AssignNewsletter.svelte', 'DeleteContacts.svelte', 'DeleteDrafts.svelte',
                     'NewsletterRemove.svelte', 'ConfirmDialog.svelte', 'seiten/Newsletters.svelte',
                     'seiten/Empfaenger.svelte', 'seiten/EmpfaengerEinzeln.svelte', 'seiten/Entwuerfe.svelte',
                     'DraftRelease.svelte', 'DraftRecipients.svelte', 'PlannedSend.svelte', 'send-time.ts',
                     'seiten/Versand.svelte', 'seiten/Mailserver.svelte', 'seiten/Senders.svelte',
                     'settings/Sending.svelte', 'LinkAddressCard.svelte', 'api.svelte.ts', 'App.svelte',
                     'seiten/BrandNewPage.svelte'):
            self.assertEqual(tl.select([self.UI + path])['level'], 'full', path)

    def test_every_listed_file_exists_and_names_browser_suites(self):
        for path, names in tl.INTERFACE.items():
            self.assertTrue((ROOT / path).is_file(), path)
            for name in names.split():
                self.assertTrue(tl.AREAS[name].get('browser'), f'{path}: {name}')


class Areas(unittest.TestCase):
    def test_every_area_points_to_something_that_exists(self):
        e2e = (ROOT / 'scripts/e2e.sh').read_text()
        for name, area in tl.AREAS.items():
            for path in area['paths']:
                self.assertTrue((ROOT / path).is_file(), f'{name}: {path}')
            if area.get('browser'):
                # The switch must end the script after its own suite, otherwise "small" runs much more.
                self.assertRegex(e2e, rf'"\$\{{{area["browser"]}:-\}}" \]\]; then (\w+; )?echo "[^"]*"; exit 0',
                                 f'{name}: e2e.sh has no switch that runs only this suite')
            for args in area.get('rust', []):
                if args[0] == '--test':
                    self.assertTrue((ROOT / f'tests/{args[1]}.rs').is_file(), f'{name}: {args}')


class Gate(unittest.TestCase):
    def needs(self, *paths, **results):
        got = tl.select(list(paths))
        needs = {job: {'result': 'success' if job in got['jobs'] else 'skipped'} for job in tl.JOBS}
        needs['level'] = {'result': 'success', 'outputs': tl.outputs(got)}
        needs.update({job: {'result': result} for job, result in results.items()})
        return needs

    def test_skipped_on_purpose_is_fine(self):
        for path in ('docs/ci.md', 'frontend/src/verwaltung/OverviewChart.svelte', 'Cargo.lock'):
            self.assertEqual(tl.gate(self.needs(path)), [], path)

    def test_needed_jobs_must_succeed(self):
        for result in ('failure', 'cancelled', 'skipped'):
            self.assertEqual(len(tl.gate(self.needs('frontend/src/verwaltung/OverviewChart.svelte', e2e=result))), 1, result)

    def test_a_failed_or_cancelled_extra_job_is_not_green(self):
        self.assertTrue(tl.gate(self.needs('docs/ci.md', site='failure')))
        self.assertTrue(tl.gate(self.needs('docs/ci.md', test='cancelled')))

    def test_failed_selection_is_not_green(self):
        needs = self.needs('docs/ci.md')
        needs['level'] = {'result': 'failure', 'outputs': {}}
        self.assertTrue(tl.gate(needs))


class Latest(unittest.TestCase):
    """`latest` only for a commit with a green full run and an image, and never backwards."""

    def promote(self, full=True, image=True, current='old', relation='ahead'):
        tagged = []
        tl.promote('abcdef0123', green_full=lambda sha: full, image_exists=lambda ref: image,
                   latest_revision=lambda: current, compare=lambda base, head: relation,
                   tag=lambda source: tagged.append(source))
        return tagged

    def test_promotes_the_tested_image(self):
        self.assertEqual(self.promote(), [f'{tl.IMAGE}:sha-abcdef0'])
        self.assertEqual(self.promote(current=None), [f'{tl.IMAGE}:sha-abcdef0'])

    def test_not_without_full_run_or_image(self):
        self.assertEqual(self.promote(full=False), [])
        self.assertEqual(self.promote(image=False), [])

    def test_never_backwards(self):
        for relation in ('behind', 'diverged', 'identical'):
            self.assertEqual(self.promote(relation=relation), [], relation)


class Workflows(unittest.TestCase):
    def test_ci_has_every_job_and_the_gate_name(self):
        ci = workflow('ci.yml')
        self.assertIn('name: test-scope (${{', ci)
        for job in ('level', 'test-scope', *tl.JOBS):
            self.assertRegex(ci, rf'(?m)^  {job}:$')
        for job in tl.JOBS:
            block = re.split(rf'(?m)^  {job}:$', ci)[1].split('\n\n  ')[0]
            if job not in ('docs', 'gitleaks'):
                self.assertIn(f"'{job}')", block, f'{job} does not ask the level')
        self.assertIn('test_level.py latest', ci)
        # A small run skips the job `scripts`: the level job checks the mapping against the pages of this change.
        self.assertIn('test-test-level.py', re.split(r'(?m)^  level:$', ci)[1].split('\n\n  ')[0])

    def test_every_main_commit_has_its_own_queue(self):
        # A shared group keeps one waiting run only: the next push would drop a full run of main.
        self.assertIn("github.ref == 'refs/heads/main' && github.sha", workflow('ci.yml'))

    def test_image_never_tags_latest_by_itself(self):
        image = workflow('image.yml')
        self.assertNotIn('value=latest', image)
        self.assertIn('test_level.py latest', image)
        self.assertIn('test_level.py require-full', image)

    def test_nightly_exists(self):
        nightly = workflow('nightly.yml')
        self.assertIn('schedule:', nightly)
        self.assertIn('test_level.py nightly', nightly)


class Links(unittest.TestCase):
    def test_broken_relative_links_are_found(self):
        text = '[a](missing.md) [b](ci.md#x) [c](https://example.test/x) [d](#here) `[e](in-code.md)`'
        self.assertEqual(tl.broken_links(ROOT / 'docs/x.md', text), ['missing.md'])


if __name__ == '__main__':
    unittest.main()

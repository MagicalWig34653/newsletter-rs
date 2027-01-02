#!/usr/bin/env python3
"""Selects the test level of a change and judges the result (.github/workflows/ci.yml, image.yml, nightly.yml).

docs: only texts. small: the checks of the touched areas (AREAS). full: everything. Anything that is not clearly
harmless is full (sign-in, rights, secrets, encryption, migrations, deleting, mail sending, sdk/php, updates and
deploy, CI and test tools, dependencies, shared code, unknown files). Rule: docs/ci.md, "Test levels".

    test_level.py select        write level/areas/e2e/jobs/base of the current GitHub event to GITHUB_OUTPUT
    test_level.py rust          Rust tests of the areas in env AREAS (small level)
    test_level.py e2e AREA      end-to-end tests of one area
    test_level.py links         fail on broken relative links in the Markdown files
    test_level.py gate          exit 1 unless every job needed for the level succeeded (env NEEDS = toJSON(needs))
    test_level.py nightly       start a full run unless the current main commit already has one
    test_level.py latest        move the image tag `latest` to GITHUB_SHA if it has a green full run and an image
    test_level.py require-full  fail unless GITHUB_SHA has a green full run (release tags)
"""
from datetime import datetime, timedelta, timezone
import json
import os
import re
import subprocess
import sys

IMAGE = 'ghcr.io/magicalwig34653/newsletter-rs'
JOBS = ('docs', 'gitleaks', 'test', 'scripts', 'e2e', 'site')
LOCKS = {'Cargo.lock', 'frontend/package-lock.json'}
MAIN = 'refs/heads/main'
# Jobs of the end-to-end tests in a full run; the parts of one job run side by side (scripts/e2e-side-by-side.sh).
PARTS = ('rust', 'browser-core browser-admin', 'browser-content browser-write')
_UI = 'frontend/src/verwaltung/'


def _suite(name, switch, script, rust=None, paths=()):
    """A browser suite of scripts/e2e.sh that runs alone, with the Rust end-to-end module that belongs to it."""
    files = [f'e2e/{script}.mjs', *([f'tests/e2e_teile/{rust}.rs'] if rust else []), *paths]
    return name, {'paths': files, 'browser': switch, 'e2e_filter': f'{rust}::' if rust else None}


# Areas that may run alone after a small change: display only, or the tests of one harmless function.
AREAS = dict([
    # Arranging the overview runs on the data of the charts suite, so both run together.
    _suite('overview', 'E2E_ONLY_OVERVIEW', 'overview', paths=('e2e/overview-layout.mjs',)),
    _suite('symbol', 'E2E_ONLY_SYMBOL', 'reader-symbol', rust='reader_symbol'),
    _suite('templates', 'E2E_ONLY_TEMPLATES', 'templates', rust='templates'),
    _suite('convert', 'E2E_ONLY_CONVERT', 'convert-blocks', rust='mail_convert'),
    _suite('groups', 'E2E_ONLY_GROUPS', 'newsletter-groups', rust='newsletter_groups'),
    _suite('address', 'E2E_ONLY_ADDRESS', 'signup-address', rust='signup_address'),
    _suite('text-edit', 'E2E_ONLY_TEXT_EDIT', 'text-edit', rust='text_edit'),
    _suite('mail-editor', 'E2E_ONLY_MAIL_EDITOR', 'mail-editor'),
    _suite('settings', 'E2E_ONLY_SETTINGS', 'settings'),
    _suite('page-loading', 'E2E_ONLY_PAGE_LOADING', 'page-loading'),
    _suite('layout', 'E2E_ONLY_LAYOUT', 'layout'),
    _suite('ui-fixes', 'E2E_ONLY_UI_FIXES', 'ui-fixes'),  # Chromium, Firefox and WebKit
    _suite('media', 'E2E_ONLY_MEDIA', 'media'),
    _suite('draft-editor', 'E2E_NUR_EDITOR', 'draft-editor'),
    _suite('drafts', 'E2E_NUR_ENTWUERFE', 'entwuerfe'),
    _suite('schedule', 'E2E_ONLY_SCHEDULE', 'scheduled-send'),
    _suite('draft-selection', 'E2E_ONLY_SELECTION', 'draft-selection'),  # also deleting from the draft view
    _suite('editability', 'E2E_NUR_EDIT', 'editability'),  # paused and sent campaigns
    _suite('assign', 'E2E_NUR_ASSIGN', 'assign'),  # hand drafts, forms, tags to another newsletter
    _suite('signup-mails', 'E2E_ONLY_SIGNUP_MAILS', 'signup-mails'),
    _suite('ai-assist', 'E2E_ONLY_AI_ASSIST', 'ai-assist'),
    _suite('tags', 'E2E_NUR_TAGS', 'tags'),
    _suite('forms', 'E2E_ONLY_FORMS', 'form-snippet'),
    _suite('form-template', 'E2E_ONLY_FORM_TEMPLATE', 'form-template'),
    _suite('protection', 'E2E_ONLY_PROTECTION', 'signup-protection'),
    _suite('audit', 'E2E_NUR_AUDIT', 'audit-log'),
    _suite('import', 'E2E_NUR_IMPORT', 'import'),
    _suite('mail-servers', 'E2E_NUR_MAILSERVERS', 'mailservers'),
    _suite('mail-check', 'E2E_NUR_MAILCHECK', 'mail-check'),
    # Texts that Rust tests and the script tests compare with the code.
    ('operator-docs', {'paths': ['docs/HANDBUCH.md', 'docs/BETRIEB.md', 'docs/deploy-anleitung.md'],
                       'rust': [['--test', 'deploy_abgleich']], 'scripts': True}),
    # Shipped in the image and shown after an update.
    ('changelog', {'paths': ['CHANGELOG.md'], 'rust': [['--test', 'version']]}),
])
# Files of the interface and the areas whose browser suites click through them. Not listed = full: sign-in and the own
# account, rights, the delete dialogs, releasing and scheduling a send, recipients, newsletters, mail servers and senders
# set-up, and everything shared (api.svelte.ts, App, Shell, navigation, messages, fields).
_INTERFACE = {
    'seiten/Uebersicht.svelte': 'overview',
    'OverviewChart.svelte': 'overview',
    'OverviewCharts.svelte': 'overview',
    'SendBars.svelte': 'overview',
    'overview-chart.ts': 'overview',
    'Envelope.svelte': 'overview drafts ui-fixes',
    'seiten/DraftEditor.svelte': 'draft-editor drafts schedule draft-selection editability assign templates '
                                 'mail-editor text-edit',
    'ColumnCue.svelte': 'draft-editor drafts',
    'draft-autosave.svelte.ts': 'draft-editor drafts',
    'mail-editor/MailEditor.svelte': 'mail-editor text-edit',
    'mail-editor/BlockSettings.svelte': 'mail-editor',
    'mail-editor/ImageSettings.svelte': 'mail-editor',
    'mail-editor/MediaPicker.svelte': 'mail-editor settings',
    'mail-editor/mail-part.ts': 'mail-editor text-edit',
    'mail-editor/typed.ts': 'mail-editor text-edit',
    'mail-editor/blocks.ts': 'mail-editor text-edit convert signup-mails',
    'mail-editor/TextEdit.svelte': 'text-edit mail-editor',
    'mail-editor/TextVersion.svelte': 'text-edit draft-editor signup-mails',
    'mail-editor/DraftVersions.svelte': 'draft-editor mail-editor',
    'mail-editor/VersionHistory.svelte': 'draft-editor mail-editor signup-mails',
    'mail-editor/ConvertBlocks.svelte': 'convert',
    'mail-editor/AiAssist.svelte': 'ai-assist',
    'seiten/Media.svelte': 'media',
    'seiten/MediumDetail.svelte': 'media',
    'MediaUpload.svelte': 'media mail-editor',
    'media.ts': 'media mail-editor settings',
    'seiten/Templates.svelte': 'templates',
    'TemplateThumb.svelte': 'templates',
    'PickTemplate.svelte': 'templates',
    'templates.ts': 'templates',
    'seiten/SignupMails.svelte': 'signup-mails',
    'seiten/SignupMail.svelte': 'signup-mails text-edit',
    'signupMails.ts': 'signup-mails',
    'PagePreview.svelte': 'signup-mails settings',
    'seiten/Einstellungen.svelte': 'settings symbol',
    'settings/Branding.svelte': 'settings symbol',
    'settings/AdminAppearance.svelte': 'settings',
    'settings/Contact.svelte': 'settings',
    'settings/Signup.svelte': 'settings',
    'settings/ImageField.svelte': 'settings',
    'settings/Preview.svelte': 'settings',
    'settings/SharePreview.svelte': 'settings',
    'settings/SaveBar.svelte': 'settings',
    'settings/form.svelte.ts': 'settings',
    'settings/model.ts': 'settings',
    'leave-guard.ts': 'media signup-mails settings',
    'MailSchalter.svelte': 'forms settings',
    'seiten/Forms.svelte': 'forms form-template tags assign',  # tags.mjs publishes and deletes forms
    'FormTemplateEditor.svelte': 'form-template',
    'form-template.ts': 'form-template',
    'seiten/SenderDetail.svelte': 'mail-servers mail-check',
    'SenderStatus.svelte': 'mail-servers mail-check',
    'senders.ts': 'mail-servers mail-check',
    'seiten/Tags.svelte': 'tags assign',
    'TagMarke.svelte': 'tags',
    'seiten/BotProtection.svelte': 'protection',
    'RejectionBreakdown.svelte': 'protection',
    'seiten/AuditLog.svelte': 'audit',
    'seiten/Import.svelte': 'import',
}
INTERFACE = {_UI + path: areas for path, areas in _INTERFACE.items()}
# Looks only (colours, hover, the frame): the layout check and the click-through fixes, the latter in all three engines.
INTERFACE.update(dict.fromkeys([_UI + 'tokens.css', _UI + 'verwaltung.css', 'src/oauth.css',
                                'frontend/src/lib/components/ui/button/button.svelte'], 'layout ui-fixes'))
_CODE = ('src/', 'frontend/', 'tests/', 'e2e/', 'deploy/', '.github/', 'scripts/', 'site/', 'sdk/', 'migrations/')


def _areas(path):
    """(areas, site) of a harmless file, or None = full."""
    found = [name for name, area in AREAS.items() if path in area['paths']] + INTERFACE.get(path, '').split()
    if found:
        return found, False
    if path.startswith('site/') or path == 'e2e/site.mjs':
        return [], True
    if not path.startswith(_CODE) and (path.startswith('docs/') or path.endswith('.md')):
        return [], False
    return None


def select(paths, force=False):
    found = [_areas(p) for p in paths]
    if force or not paths or None in found:
        return {'level': 'full', 'areas': [], 'e2e': [{'name': p, 'part': p} for p in PARTS], 'jobs': list(JOBS)}
    areas = sorted({a for names, _ in found for a in names})
    site = any(s for _, s in found)
    e2e = [{'name': a, 'area': a} for a in areas if AREAS[a].get('browser')]
    needed = {'docs', 'gitleaks'}
    if areas:
        needed.add('test')
    if any(AREAS[a].get('scripts') for a in areas):
        needed.add('scripts')
    if e2e:
        needed.add('e2e')
    if site:
        needed.add('site')
    return {'level': 'small' if areas or site else 'docs', 'areas': areas, 'e2e': e2e,
            'jobs': [j for j in JOBS if j in needed]}


def reused(selection, run):
    """The same level, proven by the pull request run `run`; only the secret scan reads the new history."""
    return {**selection, 'e2e': [], 'jobs': ['gitleaks'], 'reused': run}


def outputs(selection):
    return {key: value if isinstance(value, str) else json.dumps(value) for key, value in selection.items()}


def gate(needs):
    """Problems as text; empty = green. Jobs skipped on purpose are fine, failed or cancelled ones never."""
    level = needs.get('level', {})
    if level.get('result') != 'success' or level.get('outputs', {}).get('level') not in ('docs', 'small', 'full'):
        return ['level selection did not succeed']
    required = json.loads(level['outputs']['jobs'])
    return [f'{job}: {info["result"]}' for job, info in needs.items()
            if info['result'] != 'success' and (job in required or info['result'] != 'skipped')]


def broken_links(source, text):
    text = re.sub(r'(?ms)^ *```.*?^ *```|`[^`\n]*`', '', text)
    targets = re.findall(r'\]\(([^)\s]+)(?:\s+"[^"]*")?\)', text)
    # Concept pictures under target/ are built locally and never committed.
    return [t for t in targets if not re.match(r'[a-z]+:|#|/', t) and 'target/' not in t
            and not os.path.exists(os.path.join(os.path.dirname(source), t.split('#')[0]))]


def _output(*command):
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout


def changed_paths(event_name, event, ref):
    """Changed files of the event, or [] (= full) where there is nothing reliable to compare with."""
    diff = ('git', 'diff', '--name-only', '--no-renames', '-z')
    try:
        if event_name == 'pull_request':
            out = _output(*diff, 'HEAD^1', 'HEAD')  # merge commit of the pull request against its base
        elif event_name == 'push' and ref.startswith('refs/heads/'):
            out = _output(*diff, event['before'], event['after'])
        else:
            return []  # tags, manual and nightly runs
    except (subprocess.CalledProcessError, KeyError):
        return []  # new branch or rewritten history
    return [p for p in out.split('\0') if p]


def _api(path):
    return json.loads(_output('gh', 'api', f'repos/{os.environ["GITHUB_REPOSITORY"]}/{path}'))


def _ancestors(sha):
    return _output('git', 'rev-list', '--first-parent', '-n', '100', sha).split()


def tested_base(before, ancestors=_ancestors, api=_api):
    """The newest commit of main up to `before` that has a green run of its own, or None (= full).

    A push that waits for its run is replaced by the next one (concurrency in ci.yml). Compared with `before` alone,
    the changes of a replaced commit would never be tested.
    """
    runs = api('actions/workflows/ci.yml/runs?branch=main&status=success&per_page=100')['workflow_runs']
    green = {run['head_sha'] for run in runs if run['event'] in ('push', 'workflow_dispatch')}
    return next((sha for sha in ancestors(before) if sha in green), None)


def proof(level, before, same_base, tree, repo, now, api=_api):
    """Address of the pull request run that already tested exactly the files `tree` of this push, or None.

    Only a run of this repository from the last day whose branch contained `before`: then the merge it tested is the
    branch itself. A full run proves every level, a smaller one only the very same change (`same_base`). New lock files
    always run on main, because only main stores the caches built from them.
    """
    for run in api('actions/workflows/ci.yml/runs?event=pull_request&status=success&per_page=50')['workflow_runs']:
        if run['head_commit']['tree_id'] != tree or (run['head_repository'] or {}).get('full_name') != repo:
            continue
        if now - datetime.fromisoformat(run['updated_at'].replace('Z', '+00:00')) > timedelta(hours=24):
            continue
        change = api(f'compare/{before}...{run["head_sha"]}')
        files = {f['filename'] for f in change['files']}
        if change['status'] != 'ahead' or len(files) >= 300 or files & LOCKS:  # GitHub lists at most 300 files
            continue
        jobs = api(f'actions/runs/{run["id"]}/jobs?per_page=100')['jobs']
        green = {job['name'] for job in jobs if job['conclusion'] == 'success'}
        if 'test-scope (full)' in green or same_base and f'test-scope ({level})' in green:
            return run['html_url']
    return None


def select_main(event):
    """Selection of a push to main; anything unclear about the earlier runs means more tests, never fewer."""
    before = event['before']
    try:
        base = tested_base(before)
        paths = changed_paths('push', {**event, 'before': base}, MAIN) if base else []
        selection = {**select(paths), 'base': base or ''}
        tree = _output('git', 'rev-parse', 'HEAD^{tree}').strip()
        run = proof(selection['level'], before, base == before, tree, os.environ['GITHUB_REPOSITORY'],
                    datetime.now(timezone.utc))
    except (subprocess.CalledProcessError, KeyError, TypeError, ValueError) as error:
        print(f'full run, the earlier runs could not be read: {error!r}')
        return [], select([])
    if run:
        print(f'these files were already tested by {run}')
        selection = reused(selection, run)
    return paths, selection


def _green_full(sha):
    for run in _api(f'actions/workflows/ci.yml/runs?head_sha={sha}&per_page=100')['workflow_runs']:
        jobs = _api(f'actions/runs/{run["id"]}/jobs?per_page=100')['jobs']
        if any(j['name'] == 'test-scope (full)' and j['conclusion'] == 'success' for j in jobs):
            return run['html_url']
    return None


def _image_exists(ref):
    return subprocess.run(['docker', 'buildx', 'imagetools', 'inspect', ref], capture_output=True).returncode == 0


def _latest_revision():
    try:
        images = json.loads(_output('docker', 'buildx', 'imagetools', 'inspect', f'{IMAGE}:latest',
                                    '--format', '{{json .Image}}'))
        return images['linux/amd64']['config']['Labels']['org.opencontainers.image.revision']
    except (subprocess.CalledProcessError, KeyError, TypeError, ValueError):
        return None


def _compare(base, head):
    repo = os.environ['GITHUB_REPOSITORY']
    return _output('gh', 'api', f'repos/{repo}/compare/{base}...{head}', '--jq', '.status').strip()


def _tag_latest(source):
    subprocess.run(['docker', 'buildx', 'imagetools', 'create', '-t', f'{IMAGE}:latest', source], check=True)


def promote(sha, green_full=_green_full, image_exists=_image_exists, latest_revision=_latest_revision,
            compare=_compare, tag=_tag_latest):
    """`latest` is what the servers update to: only a fully tested commit, and never an older one than now.

    Called after the full run (ci.yml) and after the image build (image.yml); whichever finishes last finds both.
    """
    source = f'{IMAGE}:sha-{sha[:7]}'
    if not green_full(sha):
        print(f'{sha}: no green full run, latest stays')
    elif not image_exists(source):
        print(f'{source} does not exist (yet), latest stays')
    else:
        current = latest_revision()
        relation = compare(current, sha) if current else 'ahead'
        if relation != 'ahead':
            print(f'latest is {current}, {sha} is {relation} of it: latest stays')
            return
        tag(source)
        print(f'latest is now {source}')


def main(argv):
    command = argv[0] if argv else ''
    if command == 'select':
        with open(os.environ['GITHUB_EVENT_PATH']) as handle:
            event = json.load(handle)
        name = os.environ['GITHUB_EVENT_NAME']
        if name == 'push' and os.environ['GITHUB_REF'] == MAIN:
            paths, selection = select_main(event)
        else:
            labels = [label['name'] for label in event.get('pull_request', {}).get('labels', [])]
            paths = changed_paths(name, event, os.environ['GITHUB_REF'])
            selection = select(paths, force='full-tests' in labels)
        lines = ''.join(f'{k}={v}\n' for k, v in outputs(selection).items())
        print('\n'.join(paths), lines, sep='\n', end='')
        with open(os.environ['GITHUB_OUTPUT'], 'a') as handle:
            handle.write(lines)
    elif command == 'rust':
        for area in json.loads(os.environ['AREAS']):
            for args in AREAS[area].get('rust', []):
                subprocess.run(['cargo', 'test', *args], check=True)
    elif command == 'e2e':
        area = AREAS[argv[1]]
        if area['e2e_filter']:
            subprocess.run(['cargo', 'test', '--features', 'e2e', '--test', 'e2e', area['e2e_filter'], '--',
                            '--test-threads=2'], check=True)
        subprocess.run(['scripts/e2e.sh'], env={**os.environ, area['browser']: '1'}, check=True)
    elif command == 'links':
        problems = []
        for path in _output('git', 'ls-files', '-z', '*.md').split('\0'):
            if path:
                with open(path, encoding='utf-8') as handle:
                    problems += [f'{path}: {link}' for link in broken_links(path, handle.read())]
        print('\n'.join(problems) or 'all relative links resolve')
        return 1 if problems else 0
    elif command == 'gate':
        problems = gate(json.loads(os.environ['NEEDS']))
        print('\n'.join(problems) or 'all required jobs succeeded')
        return 1 if problems else 0
    elif command == 'nightly':
        repo = os.environ['GITHUB_REPOSITORY']
        sha = os.environ['GITHUB_SHA']
        done = _green_full(sha)
        if done:
            print(f'{sha} already has a green full run: {done}')
        else:
            _output('gh', 'workflow', 'run', 'ci.yml', '--repo', repo, '--ref', 'main')
            print(f'full run started for {sha}')
    elif command == 'latest':
        promote(os.environ['GITHUB_SHA'])
    elif command == 'require-full':
        sha = os.environ['GITHUB_SHA']
        done = _green_full(sha)
        print(done or f'::error::{sha} has no green "test-scope (full)": gh workflow run ci.yml --ref main')
        return 0 if done else 1
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))

#!/usr/bin/env python3
"""Selects the test level of a change and judges the result (.github/workflows/ci.yml, image.yml, nightly.yml).

docs: only texts. small: the checks of the touched areas (AREAS). full: everything. Anything that is not clearly
harmless is full (sign-in, rights, secrets, encryption, migrations, deleting, mail sending, sdk/php, updates and
deploy, CI and test tools, dependencies, shared code, unknown files). Rule: docs/ci.md, "Test levels".

    test_level.py select        write level/areas/e2e/jobs of the current GitHub event to GITHUB_OUTPUT
    test_level.py rust          Rust tests of the areas in env AREAS (small level)
    test_level.py e2e AREA      end-to-end tests of one area
    test_level.py links         fail on broken relative links in the Markdown files
    test_level.py gate          exit 1 unless every job needed for the level succeeded (env NEEDS = toJSON(needs))
    test_level.py nightly       start a full run unless the current main commit already has one
    test_level.py latest        move the image tag `latest` to GITHUB_SHA if it has a green full run and an image
    test_level.py require-full  fail unless GITHUB_SHA has a green full run (release tags)
"""
import json
import os
import re
import subprocess
import sys

IMAGE = 'ghcr.io/magicalwig34653/newsletter-rs'
JOBS = ('docs', 'gitleaks', 'test', 'scripts', 'e2e', 'site')
PARTS = ('rust', 'browser-core', 'browser-admin', 'browser-content')
_UI = 'frontend/src/verwaltung/'


def _suite(name, switch, script, rust=None, paths=()):
    """A browser suite of scripts/e2e.sh that runs alone, with the Rust end-to-end module that belongs to it."""
    files = [f'e2e/{script}.mjs', *([f'tests/e2e_teile/{rust}.rs'] if rust else []), *paths]
    return name, {'paths': files, 'browser': switch, 'e2e_filter': f'{rust}::' if rust else None}


# Areas that may run alone after a small change: display only, or the tests of one harmless function.
AREAS = dict([
    _suite('overview', 'E2E_ONLY_OVERVIEW', 'overview',
           paths=[_UI + 'OverviewChart.svelte', _UI + 'OverviewCharts.svelte', _UI + 'SendBars.svelte']),
    _suite('symbol', 'E2E_ONLY_SYMBOL', 'reader-symbol', rust='reader_symbol'),
    _suite('templates', 'E2E_ONLY_TEMPLATES', 'templates', rust='templates', paths=[_UI + 'TemplateThumb.svelte']),
    _suite('convert', 'E2E_ONLY_CONVERT', 'convert-blocks', rust='mail_convert'),
    _suite('groups', 'E2E_ONLY_GROUPS', 'newsletter-groups', rust='newsletter_groups'),
    _suite('address', 'E2E_ONLY_ADDRESS', 'signup-address', rust='signup_address'),
    _suite('text-edit', 'E2E_ONLY_TEXT_EDIT', 'text-edit', rust='text_edit'),
    _suite('mail-editor', 'E2E_ONLY_MAIL_EDITOR', 'mail-editor'),
    _suite('settings', 'E2E_ONLY_SETTINGS', 'settings'),
    _suite('page-loading', 'E2E_ONLY_PAGE_LOADING', 'page-loading'),
    # Texts that Rust tests and the script tests compare with the code.
    ('operator-docs', {'paths': ['README.md', 'docs/BETRIEB.md', 'docs/deploy-anleitung.md'],
                       'rust': [['--test', 'deploy_abgleich']], 'scripts': True}),
    # Shipped in the image and shown after an update.
    ('changelog', {'paths': ['CHANGELOG.md'], 'rust': [['--test', 'version']]}),
])
_CODE = ('src/', 'frontend/', 'tests/', 'e2e/', 'deploy/', '.github/', 'scripts/', 'site/', 'sdk/', 'migrations/')


def _areas(path):
    """(areas, site) of a harmless file, or None = full."""
    found = [name for name, area in AREAS.items() if path in area['paths']]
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


def _green_full(sha):
    repo = os.environ['GITHUB_REPOSITORY']
    runs = json.loads(_output('gh', 'api', f'repos/{repo}/actions/workflows/ci.yml/runs?head_sha={sha}&per_page=100'))
    for run in runs['workflow_runs']:
        jobs = json.loads(_output('gh', 'api', f'repos/{repo}/actions/runs/{run["id"]}/jobs?per_page=100'))['jobs']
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
        labels = [label['name'] for label in event.get('pull_request', {}).get('labels', [])]
        paths = changed_paths(name, event, os.environ['GITHUB_REF'])
        lines = ''.join(f'{k}={v}\n' for k, v in outputs(select(paths, force='full-tests' in labels)).items())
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

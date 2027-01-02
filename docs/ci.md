# CI

Why it is like this: `docs/entscheidungen.md`, “Weniger CI-Läufe” (card 5974F6C5).

| Workflow | Runs on | A new run cancels the older one |
|---|---|---|
| `ci.yml` | pull request, push to `main`, manually (= full) | yes, per PR or branch; on `main` see “Runs on main” |
| `nightly.yml` | every night, manually | no |
| `image.yml` (amd64 + arm64) | push to `main`, release tag, manually | yes, except on `main` |
| `ui-check.yml` (click-through, three browsers) | branches `ui-check/**`, pull requests that change the check, manually | yes |
| `deploy-branch.yml` | push to `main` with changed operating files; called by `image.yml` for each release | yes |

## Test levels

`scripts/test_level.py` picks the level from the changed files; the job `test-scope (docs|small|full)` at the end of
`ci.yml` is the only result that counts. It is green when every job needed for the level succeeded.

| Level | Changed files | What runs |
|---|---|---|
| docs | only `docs/` and `*.md` outside the code folders | relative links, gitleaks |
| small | only files listed in `AREAS` or `INTERFACE` (browser suites and pages of the interface), `docs/HANDBUCH.md`, `docs/BETRIEB.md`, `docs/deploy-anleitung.md`, `CHANGELOG.md`, `site/` | fmt, clippy, the tests of the touched areas, one job per area; at most 10 minutes |
| full | everything else, unknown files included | all jobs, three end-to-end jobs |

Sign-in, rights, secrets, migrations, deleting, mail sending, `sdk/php`, updates and deploy, CI and test tools,
dependencies and shared code are always full. The label `full-tests` forces full; there is no way down by hand.
A new area is added to `AREAS` only if it needs no full run, together with its test in `scripts/test-test-level.py`.

### Runs on `main`

- **A started run always ends.** Of the pushes that wait behind it only the newest runs; the ones in between show
  “cancelled” and have no result of their own. Manual and nightly runs are never replaced.
- **No change is lost:** the level compares with the newest commit of `main` that has a green run, not with the commit
  before. The changes of a replaced or red commit therefore belong to the next run. Nothing found = full.
- **Files that the pull request just tested are not tested again:** if its run tested exactly these files at the same
  or a higher level in the last 24 hours, only `gitleaks` runs, and the job `level` names that run. Changed lock files
  always run again, because only `main` stores caches.

### Pages of the interface

`INTERFACE` in `scripts/test_level.py` names, for each file under `frontend/src/verwaltung`, the browser suites that
click through it. A change to several pages runs the suites of all of them. Deleting, publishing, restoring and handing
over on a mapped page must name the suite that clicks it (`CLICKED_BY` in `scripts/test-test-level.py`; the job `level`
checks this on every run).

- Colours and frame (`tokens.css`, `verwaltung.css`, `src/oauth.css`, the shared button): `layout.mjs` (Chromium) and
  `ui-fixes.mjs` (Chromium, Firefox, WebKit).
- Not listed, so always full: sign-in and the own account, rights, the delete dialogs, releasing and scheduling a send,
  recipients, newsletters, set-up of mail servers and senders, the shared parts (`api.svelte.ts`, `App`, `Shell`,
  navigation, messages, fields) and every new file.

- Nightly: `nightly.yml` starts a full run if the head of `main` has none yet.
- `latest` (what servers on the rolling channel pull) moves only to a commit of `main` with a green
  `test-scope (full)`; after a small change it follows with the nightly run.
- A full run takes about 20 to 30 minutes, mostly depending on how long GitHub runners queue (PR 402: 27.5 min).
- A release tag builds only if its commit has that run (otherwise: `gh workflow run ci.yml --ref main` first).

## Release

Merge the version section in `CHANGELOG.md` via PR, then make and commit the click-through report of this state
(`docs/releases/ui-check/README.md`; without it the tag builds nothing), then in this order (first the draft, then the
tag):

```sh
gh release create vX.Y.Z --draft --target <SHA on main> --title vX.Y.Z --notes-file <notes>
git push origin <SHA on main>:refs/tags/vX.Y.Z
```

The `<SHA on main>` needs a green `test-scope (full)` (see above).

The tag starts `image.yml`: build and check the image, manifest into the registry, then tag `deploy-X.Y.Z`, and
finally the run publishes the draft (about 25 minutes). Never publish the release yourself: until then
`update.sh` does not see it. If the run fails, it stays a draft; “Re-run failed jobs” catches up on the rest.

## Layout

- `ci.yml`: `test` (Rust), `scripts` (operating scripts), `site`, `gitleaks` and `e2e`; a full run splits `e2e`
  into the jobs of `PARTS` in `scripts/test_level.py`: `rust`, and twice two browser parts that run at the same time on
  one machine (`scripts/e2e-side-by-side.sh`, own databases, ports and Mailpit). Locally, everything runs without
  `E2E_PART`. A new browser suite belongs in exactly one part of `scripts/e2e.sh`; `scripts/test-e2e-parts.sh` checks
  that the parts together make up the full run.
- `image.yml`: native per platform; the Swarm smoke runs in two halves side by side (`SMOKE_PART=install` and
  `upgrade`, each with its own throwaway Swarm).
- Only `main` saves caches; all other runs read them (GitHub gives 10 GB per repo).

## Triggers

- Draft PRs get no `e2e` and no `test-scope`; both start with “Ready for review”.
- Branches without a PR trigger nothing. The only schedule is `nightly.yml`.
- Before pushing workflow changes: `actionlint` (must pass without any message).
- `gitleaks` checks the history of all branches: a finding on one branch turns every PR red. False positives
  are listed with a reason in `.gitleaksignore`.

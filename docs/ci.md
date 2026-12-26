# CI

Why it is like this: `docs/entscheidungen.md`, “Weniger CI-Läufe” (card 5974F6C5).

| Workflow | Runs on | A new run cancels the older one |
|---|---|---|
| `ci.yml` | pull request, push to `main`, manually | yes, per PR or branch |
| `image.yml` (amd64 + arm64) | push to `main`, release tag, manually | yes, except on `main` |
| `ui-check.yml` (click-through, three browsers) | branches `ui-check/**`, pull requests that change the check, manually | yes |
| `deploy-branch.yml` | push to `main` with changed operating files; called by `image.yml` for each release | yes |

## Release

Merge the version section in `CHANGELOG.md` via PR, then make and commit the click-through report of this state
(`docs/releases/ui-check/README.md`; without it the tag builds nothing), then in this order (first the draft, then the
tag):

```sh
gh release create vX.Y.Z --draft --target <SHA on main> --title vX.Y.Z --notes-file <notes>
git push origin <SHA on main>:refs/tags/vX.Y.Z
```

The tag starts `image.yml`: build and check the image, manifest into the registry, then tag `deploy-X.Y.Z`, and
finally the run publishes the draft (about 25 minutes). Never publish the release yourself: until then
`update.sh` does not see it. If the run fails, it stays a draft; “Re-run failed jobs” catches up on the rest.

## Layout

- `ci.yml`: `test` (Rust), `scripts` (operating scripts), `gitleaks` and `e2e` in four jobs side by side
  (`E2E_PART`: `rust`, `browser-core`, `browser-admin`, `browser-content`). Locally, everything runs without
  `E2E_PART`. A new browser suite belongs in exactly one part of `scripts/e2e.sh`; `scripts/test-e2e-parts.sh` checks
  that the parts together make up the full run.
- `image.yml`: native per platform; the Swarm smoke runs in two halves side by side (`SMOKE_PART=install` and
  `upgrade`, each with its own throwaway Swarm).
- Only `main` saves caches; all other runs read them (GitHub gives 10 GB per repo).

## Triggers

- Draft PRs only get `test`, `scripts` and `gitleaks`; `e2e` starts with “Ready for review”.
- Branches without a PR trigger nothing. There are no schedules (`schedule`).
- Before pushing workflow changes: `actionlint` (must pass without any message).
- `gitleaks` checks the history of all branches: a finding on one branch turns every PR red. False positives
  are listed with a reason in `.gitleaksignore`.

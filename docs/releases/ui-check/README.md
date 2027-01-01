# Click-through before a release

A release tag only builds with `vX.Y.Z.json` in this folder (`scripts/release-gate.mjs`).

1. Bump the version and merge it. Start the workflow “UI check” on that state (by hand, or push a branch
   `ui-check/vX.Y.Z`). Result: artifact `test-report-ui-check` (kept for 3 days) with `report.md`, `report.json`, `images/` and `sheets/`.
2. An agent that did **not** build the change looks at every contact sheet in `sheets/`, then clicks on freely.
   Sheets keep every picture at its own width: phone and tablet of a state share one, each desktop width has its own,
   full pages and movements one per browser. A sheet identical to an earlier one is left out.
   It sets every finding in `report.json` to `false_alarm` or `accepted`, each with a `reason`, or the defect is
   fixed and the run repeated. A `critical-not-red` finding can only be dismissed with a decision of Lino, written
   into `lino_decision` (date and what was said); neither the reviewer nor another session decides that. Pictures taken during a page transition are only faithful in Chromium (Firefox and
   WebKit screenshots show just the old or the new page). New defects the rules missed become new findings and, in `e2e/ui-check/`, new rules.
3. It fills in `"reviewer": { "name": "…", "builder": "…", "sheetsViewed": 0 }` (all of `counts.sheets`) and adds to `notChecked` what it
   left out. Commit the file as `docs/releases/ui-check/vX.Y.Z.json` (`make release-gate TAG=vX.Y.Z` checks it).

The gate also refuses a report with missing test data (`seedMissed`), a step that could not run (`failed`), a missing
browser and width combination or no mails.

The report names the git trees of `frontend/` and `src/`; any later change there needs a new run.
Calibration (does the check find known defects?): branch `ui-check/image-<version>` checks the published image.

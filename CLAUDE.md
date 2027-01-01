# Guardrails for this repo

- **Public repo.** No customer or subscriber data, no secrets, no customer names in code,
  tests, images, docs or commit messages. Everything customer-specific is configuration. Example values:
  sender “Beispielpraxis”, accent colour `#0054a3`, addresses only under `example.test`.
- **Only mocks and Mailpit.** Development and tests exclusively with mocks or the test mail server Mailpit.
  Never send to real addresses.
- **No deploy, no interventions on live systems.**
- **Test red first.** First write the test and see it fail, then implement, then green.
- **Every function with a real E2E test** (`tests/e2e.rs` with feature `e2e`: program as a process against
  MariaDB and Mailpit; browser tests in `e2e/browser.mjs`).
- **Images always linux/amd64 + linux/arm64** (one multi-arch manifest). Only CI (`image.yml`) pushes to
  `ghcr.io/magicalwig34653/newsletter-rs`: on push to `main` (`sha-<kurz>`) and release tags `v*.*.*`
  (semver, `sha-<kurz>`), after green smokes; `latest` only after a green full run of that commit. No push from the Mac; server deploys stay with Lino.
- **Three test levels** (`docs/ci.md`): the job `test-scope (docs|small|full)` decides; risky or unclear changes are
  always full (`scripts/test_level.py`). A new area for small runs needs its test in `scripts/test-test-level.py`.
- **Keep the repo small.** Do not commit PDFs or images over 200 KB: attach them to the card or shrink them first
  (WebP). Concept PDFs belong on the card. The git history is not rewritten.
- Delete branches after the merge (GitHub deletes PR branches itself).
- Commit selectively with `git add <paths>`, never `git add -A`.
- Only start and remove your own containers (prefix `newsletter-rs-`); do not kill other processes.

## Commands

- `make test` – check/build the interface, `cargo fmt --check`, `clippy -D warnings`, all Rust tests against an own MariaDB
- `make e2e` – E2E tests (Rust and browser) with own containers `newsletter-rs-e2e-*`
- `make icons` – newsletter icon: image files from `frontend/icon/*.svg` to `frontend/public/icon/` (checked in;
  regenerate after every change to the SVGs). Only for administration and assistant sign-in pages, never for customer pages
- `make bilder` – screenshots of all page states to `docs/bilder/stufe1/`
- `make bilder-assistent` – mails of the assistant flow as images (`docs/bilder/assistent/`) and transcript
  (`docs/abnahme/assistent-ablauf.md`)
- `make bilder-verwaltung` – images of the administrator interface including states (`docs/bilder/verwaltung/`);
  own container names with `CONTAINER_PRAEFIX=newsletter-rs-…` (also applies to `make e2e`)
- `make layout-images` – every administration page at 1440×900 and 1280×800, light and dark (`docs/bilder/layout/`),
  also the browser test that no overview page needs vertical scrolling
- `make release-images` – every administration page on laptop, tablet and phone, light and dark, with dialogs, empty and loading lists (`target/release-images/`)
- `make overview-images` – overview with its charts and arranging it (`docs/bilder/overview/`, `docs/bilder/overview-layout/`),
  also two browser tests
- `make bilder-anmeldung` – images of sign-in with password (`docs/bilder/anmeldung/`), also a browser test
- `make spam-check-images` – spam assessment on the draft, all states (`docs/bilder/spam-check/`), also a browser test
- `make bilder-tags` – images of tags and preregistration including states (`docs/bilder/tags/`), also a browser test
- `make assign-images` – assign to another customer and page per person, all states (`docs/bilder/assign/`), also a
  browser test
- `make editability-images` – edit later (rights group, newsletter name, paused and sent campaigns), all states
  (`docs/bilder/editability/`), also a browser test
- `make write-send-images` – overview, drafts, draft and report on the way from writing to sending, phone, tablet and
  computer, light and dark, with empty, loading, error and no-rights states (`target/write-send-images/`), also a
  browser test
- `make draft-editor-images` – draft view, all states (`docs/bilder/draft-editor/`), also a browser test
- `make audit-log-images` – audit log with filters, one opened entry and all states (`docs/bilder/audit-log/`), also a
  browser test
- `make text-edit-images` – "Text ändern" in the draft, all states (`docs/bilder/text-edit/`), also a browser test
- `make mail-server-images` – mail servers in administration (one default, another one per newsletter), all states
  (`docs/bilder/mail-servers/`), also a browser test
- `make media-images` – page „Medien“, all states, 390 px and desktop, light and dark (`docs/bilder/media/`), also
  a browser test
- `make draft-selection-images` – ticking several drafts (delete, assign to another customer), all states
  (`docs/bilder/draft-selection/`, not committed), also a browser test
- `make draft-gallery-images` – drafts as tiles or list with mail preview, all states, 390 px and desktop, light and dark
  (`target/draft-gallery-images/`), also a browser test
- `make mail-editor-images` – mail editor in a draft (blocks, image from „Medien“, HTML), all states, 390 px and desktop,
  light and dark (`docs/bilder/mail-editor/`), also a browser test
- `make ai-assist-images` – AI help in the mail editor (locked without a key, setup, proposals with before and after, errors,
  daily limit; fake Claude, no real API), 390 px and desktop, light and dark (`docs/bilder/ai-assist/`), also a browser test
- `make convert-images` – pasted mail into blocks (before and after, taken, HTML piece, nothing recognised), 390 px and
  desktop, light and dark (`docs/bilder/convert/`), also a browser test
- `make signup-address-images` – address of the signup page (new, change, errors, own domain), all states
  (`target/signup-address-images/`), also a browser test
- `make schedule-images` – scheduled send (plan, change, cancel, goes out by itself), 390 px and desktop, light and
  dark (`target/scheduled-send-images/`), also a browser test
- `make form-template-images` – HTML of the sign-up forms (editor, preview in three states, publishing, versions, own
  HTML of a form), phone, tablet and desktop, light and dark (`target/form-template-images/`), also a browser test
- `make rights-images` – images of the limits when granting and removing rights (`docs/bilder/rights/`)
- `make signup-mail-images` – images of the page “Mails an Leser” (mails and pages to readers) including states (`docs/bilder/signup-mails/`), also a browser test
- `make system-mail-images` – the four system mails and reader pages as readers get them, phone and desktop, light and
  dark, with filled, tall, long and empty logo/contact data (`target/system-mail-images/`)
- `scripts/bewegtbilder-laden.sh` – short moving images (animated WebP) of the placeholders while loading to
  `target/bewegtbilder-laden/` (needs img2webp; not in the repo)
  With `FRAMES=<folder>` the single frames are kept; `scripts/bewegtbilder-vergleich.mjs` combines two recordings (old
  and new state) into before/after clips (needs ffmpeg and img2webp)
- `make customer-domain-images` – images of the address in e-mails (settings, form dialog, reader page on the
  customer address), light and dark, phone and computer (`docs/bilder/kundendomain/`)
- `make domain-images` – domain cards with their DNS entries (empty, adding, entries, not checked), 390 px and desktop,
  light and dark (`docs/bilder/domains/`), also a browser test
- `make bilder-mandanten` – images of the customer interface, light and dark (`docs/bilder/mandanten/`)
- `make bilder-node` – screens for the preferred node (settings.sh selection, setup.sh overview, dry run) light and dark
  to `docs/bilder/deploy/swarm-node-*.png`
- `make access-images` – access by role (without a role, granting, taking away, roles page), 390 px and desktop, light
  and dark (`target/access-images/`), also a browser test
- `make page-loading-images` – no page stays in its loading state: message with „Erneut versuchen“ when no usable answer comes,
  390 px and desktop, light and dark (`target/page-loading-images/`), also a browser test
- `make statistics-images` – statistics „Einfach“ and „Einfach und ausführlich“ (overview, send report, bot protection,
  page of a person; fill states), 390 px and desktop, light and dark (`target/statistics-images/`), also a browser test
- `make domain-check-images` – hint for a mistyped mail domain (signup page, embed form, administration, import preview),
  390 px and desktop, light and dark (`docs/bilder/domain-check/`), also a browser test
- `make symbol-images` – symbol of a newsletter on its reader pages (settings card, reader page, tab and home screen) to
  `target/symbol-images/`, also a browser test
- `make phone-menu-images` – phone without a bottom bar (areas through „Menü“, selection bar at the lower edge, loading),
  light and dark, WebKit (`target/phone-menu-images/`), also a browser test
- `make ui-check` – click-through of every page, dialog and button in Chromium, Firefox and WebKit with measurements
  and contact sheets (full matrix: workflow “UI check”). Without a reviewed report in `docs/releases/ui-check/` a
  release tag builds nothing (`scripts/release-gate.mjs`)
- `make undeliverable-images` – confirmation mails that did not arrive (all states, phone, tablet and desktop, light and dark, captioned)
  (`target/undeliverable-images/`), also a browser test
- `make resend-images` – send again to the unreached after an outage, all states, 390 px, tablet and desktop, light and dark
  (`target/resend-images/`), also a browser test
- `make konzept-pdf` – `docs/konzept/verwaltung.md` as PDF (without Docker); rebuild after every concept change and
  attach it to the card, do not commit
- `make update-probe` – update and rollback from the oldest supported state v0.12.0 (published old image,
  Compose and throwaway Swarm, own containers `newsletter-rs-update*`); older installations first to v0.16.0
- `make image` – multi-arch build without push
- `newsletter campaign …` – internal subcommand for campaigns (create, test, approve, report); use only against
  Mailpit and test data
- Public MCP endpoint `/mcp` with OAuth (`NEWSLETTER_MCP_HTTP=an`, `src/oauth.rs`, modelled on thermoctl);
  public MCPs always over HTTPS with OAuth, never over SSH (Lino 4.12.)
- `newsletter mcp` – the same tools over stdio, only for local tests: draft, test mail only to
  `NEWSLETTER_MCP_TEST_ADDRESSES`, approval only with the code from the last test mail, pause/resume,
  report, list, import with trial run
- `newsletter import mailchimp --angemeldet CSV --abgemeldet CSV --bereinigt CSV [--zeitzone IANA] [--json]
  [--ausfuehren]` – import from the Mailchimp export; without `--ausfuehren` a trial run. Only with invented
  files (`tests/fixtures/mailchimp/`), never real exports in the repo

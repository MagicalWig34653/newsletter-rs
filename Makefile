# Commands for development and tests. Containers carry the prefix newsletter-rs-; only those are removed.
IMAGE      ?= newsletter-rs:dev
PLATFORMS  ?= linux/amd64,linux/arm64
PLATFORM   ?= linux/arm64
SMOKE_IMAGE ?= newsletter-rs:abnahme
TEST_DB    ?= newsletter-rs-test-mariadb
# The operating scripts need Bash 4.4+; macOS ships 3.2, so use the Bash from Homebrew there.
BASH5      ?= $(shell test -x /opt/homebrew/bin/bash && echo /opt/homebrew/bin/bash || command -v bash)

.PHONY: draft-gallery-images form-template-images domain-images statistics-images phone-menu-images ui-check release-gate release-images symbol-images schedule-images signup-address-images page-loading-images ai-assist-images access-images resubscribe-images protection-images icons frontend test php-test deploy-skripte e2e bilder bilder-assistent bilder-verwaltung customer-domain-images bilder-entwuerfe spam-check-images bilder-anmeldung bilder-tags assign-images newsletter-group-images draft-editor-images text-edit-images mail-server-images editability-images draft-selection-images audit-log-images media-images rights-images layout-images bilder-mailserver bilder-mandanten bilder-node konzept-pdf image image-lokal smoke smoke-swarm image-aufraeumen update-probe signup-mail-images contact-delete-images template-images overview-images mail-editor-images convert-images system-mail-images write-send-images

# Newsletter icon: PNG and ICO files from the SVG sources in frontend/icon/ to frontend/public/icon/ (checked in).
icons:
	scripts/icons.sh

frontend:
	cd frontend && npm ci --no-audit --no-fund && npm run check && npm run build

# Format, lints, operating scripts, PHP library and all Rust tests against an own MariaDB.
test: frontend deploy-skripte php-test
	bash scripts/test-leftovers.sh
	bash scripts/test-e2e-parts.sh
	python3 -B scripts/test-test-level.py
	cargo fmt --check
	cargo clippy --all-targets --features e2e -- -D warnings
	@bash -c 'set -e; source scripts/dienste.sh; trap "container_weg $(TEST_DB)" EXIT; \
	  mariadb_start $(TEST_DB); cargo test'

# PHP library for the website's server: syntax and unit tests without network
php-test:
	@for f in sdk/php/src/*.php sdk/php/src/Exception/*.php sdk/php/tests/*.php; do php -l "$$f" >/dev/null || exit 1; done
	php sdk/php/tests/client_test.php

# setup.sh, settings.sh and update.sh --redeploy without Docker (stubs), plus shellcheck.
deploy-skripte:
	shellcheck -x deploy/swarm/*.sh deploy/compose/*.sh deploy/branch/export.sh scripts/db-common.sh scripts/backup-db.sh scripts/restore-db.sh scripts/swarm-deploy.sh scripts/daily-backup.sh scripts/pull-deploy.sh scripts/test-deploy-skripte.sh scripts/swarm-smoke.sh scripts/test-swarm-password-rollback.sh
	$(BASH5) scripts/test-deploy-skripte.sh

e2e: frontend
	scripts/e2e.sh

bilder: frontend
	scripts/bilder.sh

# Administration interface: all pages light/dark, desktop/phone to docs/bilder/verwaltung/.
bilder-verwaltung: frontend
	scripts/bilder-verwaltung.sh

# Address in mails (card 9BE7E000): settings, form dialog, reader page, light/dark, phone/desktop.
customer-domain-images: frontend
	scripts/customer-domain-images.sh

# Assign to another customer and page per person: all states (390 px and desktop, light and dark) to
# docs/bilder/assign/, also a browser test.
assign-images: frontend
	E2E_NUR_ASSIGN=1 ASSIGN_IMAGES=$(CURDIR)/docs/bilder/assign scripts/e2e.sh

# Write, check, send: overview, drafts, draft and report on phone, tablet and computer, light and dark, with empty,
# loading, error and no-rights states (target/write-send-images/, not committed), also a browser test.
write-send-images: frontend
	E2E_ONLY_WRITE_SEND=1 WRITE_SEND_IMAGES=$(CURDIR)/target/write-send-images scripts/e2e.sh

# The overview with its charts: all states (390 px and desktop, light and dark) to docs/bilder/overview/, also a
# browser test.
overview-images: frontend
	E2E_ONLY_OVERVIEW=1 OVERVIEW_IMAGES=$(CURDIR)/docs/bilder/overview LAYOUT_IMAGES=$(CURDIR)/docs/bilder/overview-layout scripts/e2e.sh

# Phone without a bottom bar: overview, recipients, menu, selection and loading, light and dark, in WebKit, to
# target/phone-menu-images/ (not committed: attach to the card), also a browser test.
phone-menu-images: frontend
	E2E_ONLY_PHONE_MENU=1 PHONE_MENU_IMAGES=$(CURDIR)/target/phone-menu-images scripts/e2e.sh

# Returned confirmation mail on the address page: 390 px and desktop, light and dark (target/undeliverable-images/),
# also a browser test.
undeliverable-images: frontend
	E2E_ONLY_UNDELIVERABLE=1 UNDELIVERABLE_IMAGES=$(CURDIR)/target/undeliverable-images scripts/e2e.sh

# Send again after an outage of the mail server: report, question, warning, still down, result; 390 px and desktop,
# light and dark (target/resend-images/), also a browser test.
resend-images: frontend
	E2E_ONLY_RESEND=1 RESEND_IMAGES=$(CURDIR)/target/resend-images scripts/e2e.sh

# Statistics "Einfach" and "Einfach und ausführlich": overview, send report, bot protection and the page of a person,
# all states (390 px and desktop, light and dark) to target/statistics-images/, also a browser test.
statistics-images: frontend
	E2E_ONLY_STATISTICS=1 STATISTICS_IMAGES=$(CURDIR)/target/statistics-images scripts/e2e.sh

# Domain cards with their DNS entries: empty, adding, entries, not checked; 390 px and desktop, light and dark to
# docs/bilder/domains/, also a browser test.
domain-images: frontend
	E2E_ONLY_DOMAINS=1 DOMAIN_IMAGES=$(CURDIR)/docs/bilder/domains scripts/e2e.sh

# Symbol of the reader pages: settings card and reader page, light/dark, desktop/phone, also a browser test.
domain-check-images: frontend
	E2E_ONLY_DOMAIN=1 DOMAIN_IMAGES=$(CURDIR)/docs/bilder/domain-check scripts/e2e.sh

symbol-images: frontend
	E2E_ONLY_SYMBOL=1 SYMBOL_IMAGES=$(CURDIR)/target/symbol-images scripts/e2e.sh

# Newsletter groups: all states (390 px and desktop, light and dark) to docs/bilder/newsletter-groups/, also a
# browser test.
signup-address-images: frontend
	E2E_ONLY_ADDRESS=1 ADDRESS_IMAGES=$(CURDIR)/target/signup-address-images scripts/e2e.sh

newsletter-group-images: frontend
	E2E_ONLY_GROUPS=1 GROUP_IMAGES=$(CURDIR)/docs/bilder/newsletter-groups scripts/e2e.sh

# Signup protection (card C613767C): settings, signup page and statistics, light/dark, desktop/phone, to
# docs/bilder/signup-protection/, also a browser test.
protection-images: frontend
	E2E_ONLY_PROTECTION=1 PROTECTION_IMAGES=$(CURDIR)/docs/bilder/signup-protection scripts/e2e.sh

# docs/bilder/editability/, also a browser test.
editability-images: frontend
	E2E_NUR_EDIT=1 EDIT_IMAGES=$(CURDIR)/docs/bilder/editability scripts/e2e.sh

# Draft view: every state (390 px and desktop, light and dark) to docs/bilder/draft-editor/, also a browser test.
draft-editor-images: frontend
	E2E_NUR_EDITOR=1 DRAFT_EDITOR_IMAGES=$(CURDIR)/docs/bilder/draft-editor scripts/e2e.sh

# Audit log: all states (390 px and desktop, light and dark) to docs/bilder/audit-log/, also a browser test.
audit-log-images: frontend
	E2E_NUR_AUDIT=1 AUDIT_IMAGES=$(CURDIR)/docs/bilder/audit-log scripts/e2e.sh

# Ticking several drafts: delete and assign, all states (390 px and desktop, light and dark) to
# docs/bilder/draft-selection/, also a browser test (not committed: attach to the card).
draft-selection-images: frontend
	E2E_ONLY_SELECTION=1 SELECTION_IMAGES=$(CURDIR)/docs/bilder/draft-selection scripts/e2e.sh

# Drafts as tiles or list in all states, also a browser test (not committed: attach to the card).
draft-gallery-images: frontend
	E2E_ONLY_GALLERY=1 GALLERY_IMAGES=$(CURDIR)/target/draft-gallery-images scripts/e2e.sh

# "Text ändern": every state (390 px and desktop, light and dark) to docs/bilder/text-edit/, also a browser test.
text-edit-images: frontend
	E2E_ONLY_TEXT_EDIT=1 TEXT_EDIT_IMAGES=$(CURDIR)/docs/bilder/text-edit scripts/e2e.sh

# Scheduled send: plan, change, cancel and the send going out by itself, light and dark, computer and phone, to
# target/scheduled-send-images/ (not committed: attach to the card), also a browser test.
schedule-images: frontend
	E2E_ONLY_SCHEDULE=1 SCHEDULE_IMAGES=$(CURDIR)/target/scheduled-send-images scripts/e2e.sh

# HTML of the sign-up forms: editor, preview, publishing, versions and own HTML of a form, all states (390 px and
# desktop, light and dark) to target/form-template-images/ (not committed: attach to the card), also a browser test.
form-template-images: frontend
	E2E_ONLY_FORM_TEMPLATE=1 FORM_TEMPLATE_IMAGES=$(CURDIR)/target/form-template-images scripts/e2e.sh

# Templates: save a draft, list, rename, new draft from a template, delete, all states (390 px and desktop, light and
# dark) in docs/bilder/templates/, also a browser test (not committed: attach to the card).
template-images: frontend
	E2E_ONLY_TEMPLATES=1 TEMPLATE_IMAGES=$(CURDIR)/docs/bilder/templates scripts/e2e.sh

# Access by role: without a role, granting one, taking it away, roles page (390 px and desktop, light and dark) to
# target/access-images/ (not committed: attach to the card), also a browser test.
access-images: frontend
	E2E_ONLY_ACCESS=1 ACCESS_IMAGES=$(CURDIR)/target/access-images scripts/e2e.sh

# No page stays in its loading state: message with „Erneut versuchen“ (390 px and desktop, light and dark) to
# target/page-loading-images/ (not committed: attach to the card), also a browser test.
page-loading-images: frontend
	E2E_ONLY_PAGE_LOADING=1 PAGE_LOADING_IMAGES=$(CURDIR)/target/page-loading-images scripts/e2e.sh

# Resubscribing unsubscribed addresses: list, dialog with and without a mail, one recipient, nobody to resubscribe,
# without the right (390 px and desktop, light and dark) to target/resubscribe-images/ (not committed: attach to the
# card), also a browser test.
resubscribe-images: frontend
	E2E_ONLY_RESUBSCRIBE=1 RESUBSCRIBE_IMAGES=$(CURDIR)/target/resubscribe-images scripts/e2e.sh

# Deleting recipients: list, dialog with number and block, single recipient, without the right (390 px and desktop,
# light and dark) to target/contact-delete-images/ (not committed: attach to the card), also a browser test.
contact-delete-images: frontend
	E2E_ONLY_CONTACT_DELETE=1 CONTACT_DELETE_IMAGES=$(CURDIR)/target/contact-delete-images scripts/e2e.sh

# AI help in the mail editor: locked without a key, set up, proposals with before and after, errors, daily limit,
# a fake Claude instead of the real API (docs/bilder/ai-assist/, WebP; needs cwebp), also a browser test.
ai-assist-images: frontend
	E2E_ONLY_AI_ASSIST=1 AI_ASSIST_IMAGES=$(CURDIR)/target/ai-assist-images scripts/e2e.sh
	mkdir -p docs/bilder/ai-assist
	for f in target/ai-assist-images/*.png; do cwebp -quiet -q 88 "$$f" -o "docs/bilder/ai-assist/$$(basename "$$f" .png).webp"; done

# Mail editor (blocks, image from „Medien“, HTML): all states, 390 px and desktop, light and dark
# (docs/bilder/mail-editor/, WebP: several pictures are over 200 KB as PNG; needs cwebp), also a browser test.
mail-editor-images: frontend
	E2E_ONLY_MAIL_EDITOR=1 MAIL_EDITOR_IMAGES=$(CURDIR)/target/mail-editor-images scripts/e2e.sh
	mkdir -p docs/bilder/mail-editor
	for f in target/mail-editor-images/*.png; do cwebp -quiet -q 88 "$$f" -o "docs/bilder/mail-editor/$$(basename "$$f" .png).webp"; done
# Page „Medien“: all states (390 px and desktop, light and dark) to docs/bilder/media/, also a browser test.
media-images: frontend
	E2E_ONLY_MEDIA=1 MEDIA_IMAGES=$(CURDIR)/docs/bilder/media scripts/e2e.sh

# Pasted mail into blocks: comparison and states, light and dark, computer and phone (docs/bilder/convert/, WebP),
# also a browser test.
convert-images: frontend
	E2E_ONLY_CONVERT=1 CONVERT_IMAGES=$(CURDIR)/target/convert-images scripts/e2e.sh
	mkdir -p docs/bilder/convert
	for f in target/convert-images/*.png; do cwebp -quiet -q 88 "$$f" -o "docs/bilder/convert/$$(basename "$$f" .png).webp"; done

# Mail servers (one default, another one per newsletter): all states (390 px and desktop, light and dark) to
# docs/bilder/mail-servers/, also a browser test.
mail-server-images: frontend
	E2E_NUR_MAILSERVERS=1 MAILSERVER_IMAGES=$(CURDIR)/docs/bilder/mail-servers scripts/e2e.sh

# Tags and tag reservation: all states (390 px and desktop, light and dark) to docs/bilder/tags/, also a browser test.
bilder-tags: frontend
	E2E_NUR_TAGS=1 TAGS_BILDER=$(CURDIR)/docs/bilder/tags scripts/e2e.sh

# No page needs scrolling: one image per page at 1440x900 and 1280x800, light and dark, to docs/bilder/layout/,
# also a browser test.
layout-images: frontend
	E2E_ONLY_LAYOUT=1 LAYOUT_IMAGES=$(CURDIR)/docs/bilder/layout scripts/e2e.sh

# Click-through of every page, dialog and button in Chromium, Firefox and WebKit; report before every release
# (docs/releases/ui-check/README.md). The full matrix runs in GitHub Actions (workflow "UI check").
ui-check: frontend
	OUT=$(CURDIR)/target/ui-check scripts/ui-check.sh
	node e2e/ui-check/report.mjs target/ui-check-report target/ui-check

# Would a release of this state be accepted? make release-gate TAG=vX.Y.Z
release-gate:
	node scripts/release-gate.mjs $(TAG)

# Every page of the administration, laptop and phone, light and dark (release pictures), to target/release-images/.
release-images: frontend
	E2E_ONLY_LAYOUT=1 RELEASE_IMAGES=$(CURDIR)/target/release-images scripts/e2e.sh

# Rights limits (who may change and remove whom): states light/dark, desktop/phone, to docs/bilder/rights/.
rights-images: frontend
	scripts/rights-images.sh

# Page "Mails an Leser": every state, light/dark, desktop/phone, to docs/bilder/signup-mails/ (also a browser test).
signup-mail-images: frontend
	E2E_ONLY_SIGNUP_MAILS=1 SIGNUP_MAIL_IMAGES=$(CURDIR)/docs/bilder/signup-mails scripts/e2e.sh

# The four system mails and four reader pages as readers get them (card 055890AC), to target/system-mail-images/.
system-mail-images: frontend
	WITH_LOGO=1 scripts/system-mail-images.sh

# Spam assessment on the draft page: every state, light/dark, desktop/phone, to docs/bilder/spam-check/ (also a browser test).
spam-check-images: frontend
	mkdir -p docs/bilder/spam-check
	E2E_NUR_ENTWUERFE=1 SPAM_IMAGES=$(CURDIR)/docs/bilder/spam-check scripts/e2e.sh

# Sign-in with password: invitation, code, second step, account, lockout to docs/bilder/anmeldung/.
bilder-anmeldung: frontend
	scripts/bilder-anmeldung.sh

# Drafts and sendings: empty lists, lists, preview beside the text or behind the switch, report (1280/390 px).
bilder-entwuerfe: frontend
	scripts/bilder-entwuerfe.sh

# Mail server page: empty, list, editing, test mail ok/error, without the right, choice in the newsletter (1280/390 px).
bilder-mandanten: frontend
	scripts/bilder-mandanten.sh

bilder-mailserver: frontend
	scripts/bilder-mailserver.sh

# Concept of the administration interface as PDF (docs/konzept/verwaltung.pdf), without Docker.
konzept-pdf:
	scripts/konzept-pdf.sh

# Update and way back of an installation from the oldest supported state v0.12.0 (Compose and throwaway swarm).
update-probe:
	docker build -t newsletter-rs-update:neu .
	scripts/update-probe.sh compose
	scripts/update-probe.sh swarm

# Flow with the assistant: pictures of the real mails and a transcript of the answers.
bilder-assistent: frontend
	scripts/bilder-assistent.sh

# Multi-arch build without push.
image:
	docker buildx build --platform $(PLATFORMS) -t $(IMAGE) .

# Acceptance: build both platforms one after the other and load them locally as one multi-arch image (no push),
# then run a smoke test per platform: make smoke PLATFORM=linux/arm64
image-lokal:
	scripts/image-lokal.sh bauen

smoke:
	scripts/smoke.sh $(PLATFORM) $(SMOKE_IMAGE)

# Screens of settings.sh and setup.sh for the preferred node (Docker fake, three nodes):
# docs/bilder/deploy/swarm-node-*.png.
bilder-node:
	scripts/bilder-node.sh

# Swarm stack on a throwaway swarm (container newsletter-rs-swarm-smoke): update.sh with dry run,
# first installation, signup through to the mail in Mailpit, update and way back.
smoke-swarm:
	scripts/swarm-smoke.sh $(SMOKE_IMAGE)

image-aufraeumen:
	scripts/image-lokal.sh aufraeumen

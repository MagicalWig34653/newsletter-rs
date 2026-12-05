# Befehle für Entwicklung und Tests. Container tragen das Präfix newsletter-rs-; entfernt werden nur diese.
IMAGE      ?= newsletter-rs:dev
PLATFORMS  ?= linux/amd64,linux/arm64
PLATFORM   ?= linux/arm64
SMOKE_IMAGE ?= newsletter-rs:abnahme
TEST_DB    ?= newsletter-rs-test-mariadb
# Betriebsskripte brauchen Bash 4.4+; macOS liefert 3.2, dann die Bash aus Homebrew.
BASH5      ?= $(shell test -x /opt/homebrew/bin/bash && echo /opt/homebrew/bin/bash || command -v bash)

.PHONY: frontend test php-test deploy-skripte e2e bilder bilder-assistent bilder-verwaltung konzept-pdf gesamtprobe image image-lokal smoke smoke-swarm image-aufraeumen

frontend:
	cd frontend && npm ci --no-audit --no-fund && npm run check && npm run build

# Format, Lints, Betriebsskripte, PHP-Bibliothek und alle Rust-Tests gegen eine eigene MariaDB.
test: frontend deploy-skripte php-test
	cargo fmt --check
	cargo clippy --all-targets --features e2e -- -D warnings
	@bash -c 'set -e; source scripts/dienste.sh; trap "container_weg $(TEST_DB)" EXIT; \
	  mariadb_start $(TEST_DB); cargo test'

# PHP-Bibliothek für den Server der Website: Syntax und Einheitentests ohne Netz
php-test:
	@for f in sdk/php/src/*.php sdk/php/src/Exception/*.php sdk/php/tests/*.php; do php -l "$$f" >/dev/null || exit 1; done
	php sdk/php/tests/client_test.php

# setup.sh, settings.sh und update.sh --redeploy ohne Docker (Stubs), dazu shellcheck.
deploy-skripte:
	shellcheck deploy/swarm/*.sh scripts/test-deploy-skripte.sh scripts/swarm-smoke.sh
	$(BASH5) scripts/test-deploy-skripte.sh

e2e: frontend
	scripts/e2e.sh

bilder: frontend
	scripts/bilder.sh

# Verwalter-Oberfläche: alle Seiten hell/dunkel, Desktop/Handy nach docs/bilder/verwaltung/.
bilder-verwaltung: frontend
	scripts/bilder-verwaltung.sh

# Konzept der Verwalter-Oberfläche als PDF (docs/konzept/verwaltung.pdf), ohne Docker.
konzept-pdf:
	scripts/konzept-pdf.sh

# Ablauf mit dem Assistenten: Bilder der echten Mails und Mitschnitt der Antworten.
bilder-assistent: frontend
	scripts/bilder-assistent.sh

# Gesamtprobe der ersten Stufe mit Docker Compose (deploy/compose/compose.yaml, MariaDB, Mailpit) und dem CI-Abbild
# aus GHCR: Bilder nach docs/bilder/gesamtprobe/, Mitschnitt nach docs/abnahme/gesamtprobe-ablauf.md.
# Anderer Stand: make gesamtprobe GESAMTPROBE_TAG=sha-<kurz>
GESAMTPROBE_TAG ?=
gesamtprobe:
	scripts/gesamtprobe.sh $(GESAMTPROBE_TAG)

# Multi-Arch-Build ohne Push.
image:
	docker buildx build --platform $(PLATFORMS) -t $(IMAGE) .

# Abnahme: beide Plattformen nacheinander bauen und als ein Multi-Arch-Abbild lokal laden (ohne Push),
# dann je Plattform einen Smoke-Test fahren: make smoke PLATFORM=linux/arm64
image-lokal:
	scripts/image-lokal.sh bauen

smoke:
	scripts/smoke.sh $(PLATFORM) $(SMOKE_IMAGE)

# Swarm-Stack auf einem Wegwerf-Swarm (Container newsletter-rs-swarm-smoke): update.sh mit Trockenlauf,
# Erstinstallation, Anmeldung bis zur Mail in Mailpit, Update und Rückweg.
smoke-swarm:
	scripts/swarm-smoke.sh $(SMOKE_IMAGE)

image-aufraeumen:
	scripts/image-lokal.sh aufraeumen

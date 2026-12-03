# Befehle für Entwicklung und Tests. Container tragen das Präfix newsletter-rs-; entfernt werden nur diese.
IMAGE      ?= newsletter-rs:dev
PLATFORMS  ?= linux/amd64,linux/arm64
TEST_DB    ?= newsletter-rs-test-mariadb

.PHONY: frontend test e2e bilder image

frontend:
	cd frontend && npm ci --no-audit --no-fund && npm run check && npm run build

# Format, Lints und alle Rust-Tests gegen eine eigene MariaDB.
test: frontend
	cargo fmt --check
	cargo clippy --all-targets --features e2e -- -D warnings
	@bash -c 'set -e; source scripts/dienste.sh; trap "container_weg $(TEST_DB)" EXIT; \
	  mariadb_start $(TEST_DB); cargo test'

e2e: frontend
	scripts/e2e.sh

bilder: frontend
	scripts/bilder.sh

# Multi-Arch-Build ohne Push.
image:
	docker buildx build --platform $(PLATFORMS) -t $(IMAGE) .

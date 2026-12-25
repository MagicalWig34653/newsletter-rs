# Leitplanken für dieses Repo

- **Öffentliches Repo.** Keine Kunden- oder Abonnentendaten, keine Geheimnisse, keine Kundennamen in Code,
  Tests, Bildern, Doku oder Commit-Nachrichten. Alles Kundenspezifische ist Konfiguration. Beispielwerte:
  Absender „Beispielpraxis“, Akzentfarbe `#0054a3`, Adressen nur unter `example.test`.
- **Nur Mocks und Mailpit.** Entwicklung und Tests ausschließlich mit Mocks bzw. dem Testmailserver Mailpit.
  Nie an echte Adressen senden.
- **Kein Deploy, keine Eingriffe an Live-Systemen.**
- **Test zuerst rot.** Erst den Test schreiben und scheitern sehen, dann umsetzen, dann grün.
- **Jede Funktion mit echtem E2E-Test** (`tests/e2e.rs` mit Feature `e2e`: Programm als Prozess gegen
  MariaDB und Mailpit; Browser-Tests in `e2e/browser.mjs`).
- **Images immer linux/amd64 + linux/arm64** (ein Multi-Arch-Manifest). Nur die CI (`image.yml`) pusht nach
  `ghcr.io/magicalwig34653/newsletter-rs`: bei Push auf `main` (`sha-<kurz>`, `latest`) und Release-Tags `v*.*.*`
  (Semver, `sha-<kurz>`), nach grünen Smokes. Kein Push vom Mac; Server-Deploys bleiben bei Lino.
- **Repo klein halten.** Keine PDFs und Bilder über 200 KB committen: an die Karte hängen oder vorher verkleinern
  (WebP). Konzept-PDFs gehören an die Karte. Die Git-Historie wird nicht umgeschrieben.
- Branches nach dem Merge löschen (GitHub löscht PR-Branches selbst).
- Commits gezielt mit `git add <pfade>`, nie `git add -A`.
- Nur eigene Container (Präfix `newsletter-rs-`) starten und entfernen; keine fremden Prozesse beenden.

## Befehle

- `make test` – Oberfläche prüfen/bauen, `cargo fmt --check`, `clippy -D warnings`, alle Rust-Tests gegen eigene MariaDB
- `make e2e` – E2E-Tests (Rust und Browser) mit eigenen Containern `newsletter-rs-e2e-*`
- `make icons` – Newsletter-Icon: Bilddateien aus `frontend/icon/*.svg` nach `frontend/public/icon/` (eingecheckt;
  nach jeder Änderung an den SVG neu erzeugen). Nur für Verwaltung und Assistenten-Anmeldeseiten, nie für Kundenseiten
- `make bilder` – Screenshots aller Seitenzustände nach `docs/bilder/stufe1/`
- `make bilder-assistent` – Mails des Assistenten-Ablaufs als Bilder (`docs/bilder/assistent/`) und Mitschnitt
  (`docs/abnahme/assistent-ablauf.md`)
- `make bilder-verwaltung` – Bilder der Verwalter-Oberfläche samt Zuständen (`docs/bilder/verwaltung/`);
  eigene Container-Namen mit `CONTAINER_PRAEFIX=newsletter-rs-…` (gilt auch für `make e2e`)
- `make layout-images` – every administration page at 1440×900 and 1280×800, light and dark (`docs/bilder/layout/`),
  also the browser test that no overview page needs vertical scrolling
- `make release-images` – every administration page on laptop, tablet and phone, light and dark, with dialogs, empty and loading lists (`target/release-images/`)
- `make bilder-anmeldung` – Bilder der Anmeldung mit Passwort (`docs/bilder/anmeldung/`), nebenbei Browser-Test
- `make spam-check-images` – Spam-Einschätzung am Entwurf, alle Zustände (`docs/bilder/spam-check/`), nebenbei Browser-Test
- `make bilder-tags` – Bilder zu Tags und Vormerkung samt Zuständen (`docs/bilder/tags/`), nebenbei Browser-Test
- `make assign-images` – assign to another customer and page per person, all states (`docs/bilder/assign/`), also a
  browser test
- `make editability-images` – edit later (rights group, newsletter name, paused and sent campaigns), all states
  (`docs/bilder/editability/`), also a browser test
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
- `make rights-images` – Bilder zu den Grenzen beim Vergeben und Entfernen von Rechten (`docs/bilder/rights/`)
- `make signup-mail-images` – Bilder der Seite „Mails an Leser“ (Mails und Seiten an Leser) samt Zuständen (`docs/bilder/signup-mails/`), nebenbei Browser-Test
- `make system-mail-images` – the four system mails and reader pages as readers get them, phone and desktop, light and
  dark, with filled, tall, long and empty logo/contact data (`target/system-mail-images/`)
- `scripts/bewegtbilder-laden.sh` – kurze Bewegtbilder (animiertes WebP) der Platzhalter beim Laden nach
  `target/bewegtbilder-laden/` (braucht img2webp; nicht im Repo)
  Mit `FRAMES=<Ordner>` bleiben die Einzelbilder erhalten; `scripts/bewegtbilder-vergleich.mjs` setzt zwei Aufnahmen (alter
  und neuer Stand) zu Vorher/Nachher-Clips zusammen (braucht ffmpeg und img2webp)
- `make customer-domain-images` – Bilder zur Adresse in E-Mails (Einstellungen, Formular-Dialog, Leserseite auf der
  Kunden-Adresse), hell und dunkel, Handy und Rechner (`docs/bilder/kundendomain/`)
- `make bilder-mandanten` – Bilder der Kunden-Oberfläche, hell und dunkel (`docs/bilder/mandanten/`)
- `make bilder-node` – Masken zum bevorzugten Node (settings.sh-Auswahl, setup.sh-Übersicht, Trockenlauf) hell und dunkel
  nach `docs/bilder/deploy/swarm-node-*.png`
- `make access-images` – access by role (without a role, granting, taking away, roles page), 390 px and desktop, light
  and dark (`target/access-images/`), also a browser test
- `make page-loading-images` – no page stays in its loading state: message with „Erneut versuchen“ when no usable answer comes,
  390 px and desktop, light and dark (`target/page-loading-images/`), also a browser test
- `make statistics-images` – statistics „Einfach“ and „Einfach und ausführlich“ (overview, send report, bot protection,
  page of a person; fill states), 390 px and desktop, light and dark (`target/statistics-images/`), also a browser test
- `make symbol-images` – symbol of a newsletter on its reader pages (settings card, reader page, tab and home screen) to
  `target/symbol-images/`, also a browser test
- `make konzept-pdf` – `docs/konzept/verwaltung.md` als PDF (ohne Docker); nach jeder Konzeptänderung neu bauen und an
  die Karte hängen, nicht committen
- `make update-probe` – Update und Rückweg vom ältesten unterstützten Stand v0.12.0 (veröffentlichtes altes Abbild,
  Compose und Wegwerf-Swarm, eigene Container `newsletter-rs-update*`); ältere Installationen zuerst auf v0.16.0
- `make image` – Multi-Arch-Build ohne Push
- `newsletter campaign …` – internes Unterkommando für Newsletter (anlegen, testen, freigeben, Bericht); nur gegen
  Mailpit und Testdaten verwenden
- Öffentlicher MCP-Endpunkt `/mcp` mit OAuth (`NEWSLETTER_MCP_HTTP=an`, `src/oauth.rs`, Vorbild thermoctl);
  öffentliche MCPs immer per HTTPS mit OAuth, nie per SSH (Lino 4.12.)
- `newsletter mcp` – dieselben Werkzeuge über stdio, nur für lokale Tests: Entwurf, Test-Mail nur an
  `NEWSLETTER_MCP_TEST_ADDRESSES`, Freigabe nur mit dem Code aus der letzten Test-Mail, Anhalten/Fortsetzen,
  Bericht, Liste, Import mit Probelauf
- `newsletter import mailchimp --angemeldet CSV --abgemeldet CSV --bereinigt CSV [--zeitzone IANA] [--json]
  [--ausfuehren]` – Import aus dem Mailchimp-Export; ohne `--ausfuehren` Trockenlauf. Nur mit erfundenen
  Dateien (`tests/fixtures/mailchimp/`), echte Exporte nie ins Repo

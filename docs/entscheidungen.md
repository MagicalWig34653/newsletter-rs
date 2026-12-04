# Entscheidungen

Kurze ADRs: je Eintrag Datum, Entscheidung, Grund. Neue Einträge unten anfügen. Grundlage für Betrieb und Deploy
ist das Regelwerk für Server-Projekte (Orchestrator, `docs/regelwerk-server-projekte.md`).

## 2026-12-04 Betrieb im Swarm wie Todolino/Timetrack

- **Entscheidung:** Swarm-Stack `deploy/swarm/stack.yaml` mit `deploy/swarm/update.sh` (Trockenlauf, Backup,
  Migrationsjob, rollierend, Rückweg) und Abbild `ghcr.io/magicalwig34653/newsletter-rs` (linux/amd64 + linux/arm64,
  Tags `sha-<kurz>` und `latest` bei jedem Push auf `main`, Semver bei Releases `v1.2.3`).
- **Grund:** Lino 4.12. ~18:10 „Mach dass es so läuft wie Timetrack oder Todolino“; damit ist auch das neue
  GHCR-Paket `newsletter-rs` gewollt. Aufbau nach der Vorlage `vorlagen/server-projekt` des Regelwerks.

## 2026-12-04 Eine `.env` im Wurzelordner für Swarm und Compose

- **Entscheidung:** `.env.example` liegt im Wurzelordner und ersetzt `deploy/beispiel.env`. Compose zieht nach
  `deploy/compose/compose.yaml` um und liest dieselbe `.env`; es behält eigene MariaDB und Mailpit für einen Host
  ohne Swarm und hält die Passwörter weiter in `.env` (Regel COMPOSE ist „kann“).
- **Grund:** Regeln ENV-WURZEL/ENV-ORT; keine zweite Env-Datei neben der neuen. Compose bleibt als zweiter Weg (F4).

## 2026-12-04 Geheimnisse als `DATABASE_URL_FILE` und `SMTP_PASS_FILE`

- **Entscheidung:** Das Programm liest `DATABASE_URL` und `SMTP_PASS` wahlweise aus einer Datei (`*_FILE`); beides
  zugleich ist ein Fehler. Im Swarm sind das die Secrets `<STACK>_database_url` und `<STACK>_smtp_pass`.
- **Grund:** Regel SECRETS. Die ganze Datenbank-URL als ein Secret statt Host/Nutzer/Passwort einzeln: kleinste
  Änderung am Programm, Host und TLS-Optionen (`?ssl-mode=required`) stehen mit im Secret.

## 2026-12-04 Migration als Einmal-Job, `/health` und `/ready`

- **Entscheidung:** `newsletter migrate` spielt die Migrationen unter der bestehenden Sperre
  `GET_LOCK('migration:<db>')` ein; im Swarm migrieren die Repliken nicht selbst (`NEWSLETTER_MIGRATE_ON_START=aus`).
  `/health` prüft nur den Prozess, `/ready` Datenbank und Schema (alle Migrationen dieses Abbilds eingespielt, neuere
  stören nicht). `/healthz` bleibt als Alias von `/ready`; `newsletter healthcheck` prüft `/ready`. Ohne Swarm
  (Compose, Tests) bleibt das Einspielen beim Start der Standard.
- **Grund:** Regeln MIGRATION-JOB und HEALTH. Weil `/ready` neuere Migrationen duldet, startet beim Rückweg das
  vorige Abbild gegen das neuere Schema (expand/contract); vorher brach `sqlx` den Start dann ab.

## 2026-12-04 Eine Replik

- **Entscheidung:** `NEWSLETTER_REPLICAS=1` als Standard, `order: start-first` beim Update.
- **Grund:** Die Drosselung der Anmeldungen zählt im Prozessspeicher (Konzept, Abschnitt 6); mehrere Repliken
  hätten je eigene Zähler. Der Versand ist per `GET_LOCK('versand:<db>')` und `SKIP LOCKED` gegen Doppelläufe
  geschützt, daher ist die kurze Überlappung zweier Instanzen beim Update unschädlich.

## 2026-12-04 Entscheidungen in dieser Datei statt `docs/adr/`

- **Entscheidung:** ADRs stehen hier in `docs/entscheidungen.md`.
- **Grund:** Pflege-Takt des Orchestrators (Lino 4.12.) verlangt diese Datei; die Regel ADR ist „soll“.

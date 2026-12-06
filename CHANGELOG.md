# Änderungen

Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/). `deploy/swarm/update.sh` zeigt diese Liste
vor jedem Update; sie liegt im Abbild unter `/usr/share/newsletter/CHANGELOG.md`.

## [Unveröffentlicht]

### Neu
- Betrieb auf Formular-Backend-Niveau: `deploy/swarm/lib.sh` gibt allen Skripten dieselbe Terminal-Oberfläche
  (whiptail/dialog, sonst Zeilenmodus; `--yes`, `--no-tui`, `--no-color` für CI). `setup.sh` fragt nur noch Adresse,
  Datenbank bzw. Postausgang und die erste Person mit Zugang (höchstens vier Fragen, Passwörter werden erzeugt),
  `update.sh` zeigt „Was ist neu“ und fragt genau einmal.
- Compose komplett: `deploy/compose/{setup,settings,update,admin,healthcheck,backup,restore}.sh`; Beispiel für den
  TLS-Proxy in `deploy/proxy/nginx.conf.example`. `healthcheck.sh` nennt die laufende Version.
- `/health` und `/ready` melden die Programmversion.
- Der Absendername wird in der Verwaltung unter *Einstellungen* geändert (Recht `einstellungen.aendern`, gilt
  sofort, wird gespeichert); `setup.sh` fragt ihn nicht mehr.
- Der Mailchimp-Import nimmt das Export-ZIP direkt an (*Verwaltung → Import* und `import mailchimp --zip`);
  `UNSUB_TIME`/`CLEAN_TIME` im Feld der Angemeldeten wird abgelehnt.
- *Verwaltung → Import* zeigt nach dem Probelauf Angemeldet, Abgemeldet und Bereinigt je in den Dateien, neu und
  geändert; die ZIP-Datei ist der erste Weg, einzelne CSV-Dateien liegen zugeklappt darunter.
- Swarm-Stack `deploy/swarm/stack.yaml` mit `update.sh` (Trockenlauf, Backup, Migrationsjob, Rückweg) nach dem
  Regelwerk für Server-Projekte; Abbild `ghcr.io/magicalwig34653/newsletter-rs` für linux/amd64 und linux/arm64.
- `GET /health` (Prozess lebt) und `GET /ready` (Datenbank erreichbar, Schema auf Stand); `/healthz` bleibt als
  Alias von `/ready`.
- `newsletter migrate` spielt die Migrationen als Einmal-Job ein; `NEWSLETTER_MIGRATE_ON_START=aus` schaltet das
  Einspielen beim Start ab (im Swarm gesetzt).
- Geheimnisse aus Dateien: `DATABASE_URL_FILE` und `SMTP_PASS_FILE` (Swarm-Secrets).
- `newsletter --version` nennt Version und Commit.

### Geändert
- Umgebungsdatei: `.env.example` im Wurzelordner statt `deploy/beispiel.env`; Compose liegt unter
  `deploy/compose/compose.yaml` und liest dieselbe `.env`.

## [0.1.0] – 2026-12-03

- Anmeldung mit Double-Opt-in, Abmeldung, Versand mit Drosselung, Assistent (MCP), Mailchimp-Import,
  Verwalter-Oberfläche.

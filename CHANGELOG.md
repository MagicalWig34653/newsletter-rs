# Änderungen

Format nach [Keep a Changelog](https://keepachangelog.com/de/1.1.0/). `deploy/swarm/update.sh` zeigt diese Liste
vor jedem Update; sie liegt im Abbild unter `/usr/share/newsletter/CHANGELOG.md`.

## [Unveröffentlicht]

### Wichtig beim Update
- Anmeldeseite, Versand, Bericht- und Prüfadressen, Foto-Quellen, Assistent und Website-Anbindung stehen jetzt in der
  Verwaltung unter „Einstellungen“. Der erste Start übernimmt die Werte aus `.env` bzw. den Website-Secrets einmal;
  danach wirken sie auf dem Server nicht mehr. Nichts von Hand zu tun.
- Neu ist der Schlüssel `NEWSLETTER_ENCRYPTION_KEY` (Swarm: Secret `<STACK>_encryption_key`, legt `update.sh` an;
  Compose: in `.env` eintragen, `openssl rand -base64 32`). Ohne ihn startet das Programm nicht.
- Der erste Start übernimmt `SMTP_*` samt Passwort, Absender und Grenzen einmalig als Standard-Mailserver (Swarm:
  `update.sh` bindet dafür `<STACK>_smtp_pass` weiter ein). Danach „Test-Mail an mich“ schicken. Secret und `SMTP_*`
  erst nach dem ersten Versand entfernen.
- Rückweg auf das vorige Abbild: Swarm `update.sh --rollback`; Compose alten Tag und
  `NEWSLETTER_MIGRATE_ON_START=aus` in `.env`. Deploy-Anleitung, „Rückweg hinter die Mailserver-Verwaltung“.

### Neu
- `deploy/swarm/setup.sh` zeigt im Terminal eine Übersicht und fragt nur noch den Server ab; Ressourcen und Protokoll
  unter „Erweitert“. Die Optionen `--report-to`, `--test-addresses`, `--website-key-file` und
  `--turnstile-secret-file` entfallen. `settings.sh` zeigt nur noch Server-Werte.
- *Verwaltung → Einstellungen*: Einwilligungsstand, Bericht- und Prüfadressen, Zustellversuche, Versandtakt,
  Foto-Quellen und Assistent an/aus, je mit Vorgabe.
- *Verwaltung → Mailserver*: mehrere Mailserver mit Absender, Antwortadresse und Versandgrenzen anlegen, ändern,
  löschen, zum Standard machen und mit „Test-Mail an mich“ prüfen (Recht „Mailserver einrichten“). Das Passwort
  steht verschlüsselt in der Datenbank und wird nie angezeigt.
- Jeder Newsletter wählt seinen Mailserver (*Versände → Test und Freigabe*); Vorgabe ist der Standard.
- Grundlage für mehrere Mandanten: Tabelle `mandanten`, `mandant_id` an Kontakten, Newslettern, Gruppen, Fotos und
  Protokoll (vorerst nur Mandant 1).
- Betrieb auf Formular-Backend-Niveau: `deploy/swarm/lib.sh` gibt allen Skripten dieselbe Terminal-Oberfläche
  (whiptail/dialog, sonst Zeilenmodus, auch im Menü von `settings.sh`; die Menüs nennen deutsche Bezeichnungen,
  Passkey-Domain/-Ursprung, Importordner und Turnstile-Prüfadresse nur noch per `--set`; `--yes`, `--no-tui`, `--no-color` für CI). `setup.sh` fragt nur noch Adresse,
  Datenbank (Swarm) und die erste Person mit Zugang (Passwörter und Schlüssel werden erzeugt),
  `update.sh` zeigt „Was ist neu“ und fragt genau einmal.
- Compose komplett: `deploy/compose/{setup,settings,update,admin,healthcheck,backup,restore}.sh`; Beispiel für den
  TLS-Proxy in `deploy/proxy/nginx.conf.example`. `healthcheck.sh` nennt die laufende Version.
- `/health` und `/ready` melden die Programmversion.
- Compose: `update.sh` legt den fehlenden `NEWSLETTER_ENCRYPTION_KEY` selbst an; `update.sh --rollback` geht über die
  Mailserver-Umstellung zurück (`NEWSLETTER_MIGRATE_ON_START=aus`, beim nächsten Update wieder an).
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
- `setup.sh` fragt nur noch die Technik ab (keine Absender- und Postausgangs-Optionen mehr); Versandgrenzen und
  Absendername gelten je Mailserver statt aus `NEWSLETTER_SEND_PER_*` und `NEWSLETTER_SENDER_NAME`.
- Umgebungsdatei: `.env.example` im Wurzelordner statt `deploy/beispiel.env`; Compose liegt unter
  `deploy/compose/compose.yaml` und liest dieselbe `.env`.

## [0.1.0] – 2026-12-03

- Anmeldung mit Double-Opt-in, Abmeldung, Versand mit Drosselung, Assistent (MCP), Mailchimp-Import,
  Verwalter-Oberfläche.

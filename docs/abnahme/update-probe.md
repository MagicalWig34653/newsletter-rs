# Update-Probe: vom Stand vor der Mailserver-Verwaltung und zurück (7.12.2026)

`make update-probe` (`scripts/update-probe.sh compose|swarm`): Installation mit den Betriebsdateien von `df20f23` und
dem veröffentlichten Abbild `newsletter-rs:sha-df20f23`, Altdaten (4 Empfänger, 1 fertiger Versand, 1 Versand mit
offenen Sendungen, 1 Entwurf, `SMTP_*` samt Passwort aus der Umgebung, kein Schlüssel). Dann Update, Rückweg auf das
alte Abbild mit migrierter Datenbank, erneutes Update. Nur Mailpit und `example.test`, arm64.

## Grün

### Compose

```text
[13:48:50] Update-Probe compose: ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 -> newsletter-rs-update:neu (arm64)
[13:48:50] Compose: Installation Stand df20f23 (ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23)
[13:48:57] Altdaten: 3 angemeldete Empfänger, 1 unbestätigter, 1 fertiger Versand, 1 Versand an der Tagesgrenze, 1 Entwurf
[13:49:00] Altstand: 4 Kontakte, 3 Newsletter, 4 versendet, 2 offen
[13:49:00] Update ohne Schlüssel: muss vor jeder Änderung abbrechen
    error while interpolating services.app.environment.NEWSLETTER_ENCRYPTION_KEY: required variable NEWSLETTER_ENCRYPTION_KEY is missing a value: NEWSLETTER_ENCRYPTION_KEY fehlt in .env - Wert mit 'openssl rand -base64 32' erzeuge
[13:49:00] Update mit Schlüssel (eine Zeile in .env wie in der Anleitung)
[13:49:02] Prüfen: Daten, übernommener Mailserver, Anmeldung, Weiterversand
[13:49:02] Mailserver: mailpit|1025|required|Praxis am Beispielweg|newsletter@example.test|100|1000|4|1|postausgang|Passwort verschlüsselt
[13:49:03] Neuer Stand läuft: 5 Kontakte, 3 Newsletter, 6 versendet, 0 offen
[13:49:03] Rückweg: nur .env (alter Tag, NEWSLETTER_MIGRATE_ON_START=aus), Checkout bleibt
[13:49:04] Prüfen auf dem alten Abbild mit migrierter Datenbank: Anmeldung, neuer Versand über die Verwaltung
[13:49:04] Erwartet: Befehle im alten Abbild lehnen ab: 2026-12-07T12:49:04.219421Z ERROR newsletter: Abbruch: Datenbank: migration 14 was previously applied but is missing in the resolved migrations
[13:49:05] Rückweg läuft: 6 Kontakte, 5 Newsletter, 9 versendet, 0 offen
[13:49:05] Erneutes Update
[13:49:05] Prüfen nach erneutem Update: Mailserver unverändert, Entwurf aus dem Rückweg geht raus
[13:49:06] Erneut aktualisiert: 6 Kontakte, 5 Newsletter, 12 versendet, 0 offen
[13:49:06] UPDATE-PROBE GRÜN (compose)
```

### Swarm (Wegwerf-Swarm)

```text
[13:53:21] Update-Probe swarm: ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 -> newsletter-rs-update:neu (arm64)
[13:53:21] Swarm: Wegwerf-Swarm newsletter-rs-update-swarm
[13:53:52] Installation Stand df20f23 mit dem alten setup.sh
[13:54:38] Altdaten: 3 angemeldete Empfänger, 1 unbestätigter, 1 fertiger Versand, 1 Versand an der Tagesgrenze, 1 Entwurf
[13:54:40] Altstand: 4 Kontakte, 3 Newsletter, 4 versendet, 2 offen
[13:54:40] Update mit dem neuen Checkout: update.sh --dry-run, dann update.sh --tag sha-0000neu --yes (keine Handarbeit)
==> Update ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 -> ghcr.io/magicalwig34653/newsletter-rs:sha-0000neu
==> Änderungsliste (CHANGELOG.md im neuen Abbild)
==> Backup der Datenbank vor dem Update
==> Secret newsletter_encryption_key fehlt (Update vom alten Stand): wird einmal neu erzeugt (openssl rand -base64 32)
==> Migrationsjob newsletter_migrate mit sha-0000neu (DB-Sperre)
==> Stack rollierend aktualisieren (start-first, Swarm rollt bei Fehler zurück)
==> Bereitschaft prüfen (/ready über den Healthcheck)
    bereit: 1/1 Repliken auf sha-0000neu
==> fertig: sha-0000neu (Rückweg auf sha-df20f23: /var/folders/fv/g68cb08n70qg4kf8hl3tzl0c0000gn/T/tmp.g7oJLidFka/srv/newsletter/deploy/swarm/update.sh --rollback)
[13:55:28] Prüfen: Daten, übernommener Mailserver, Anmeldung, Weiterversand
[13:55:28] Mailserver: 172.17.0.5|1025|required|Praxis am Beispielweg|newsletter@example.test|100|1000|4|1|postausgang|Passwort verschlüsselt
[13:55:29] Neuer Stand läuft: 5 Kontakte, 3 Newsletter, 6 versendet, 0 offen
[13:55:29] Rückweg: update.sh --rollback
==> Rollback: ghcr.io/magicalwig34653/newsletter-rs:sha-0000neu -> ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 (ohne Migration; expand/contract hält das Schema passend)
==> Bereitschaft prüfen (/ready über den Healthcheck)
    bereit: 1/1 Repliken auf sha-df20f23
==> fertig (rollback)
[13:56:06] Prüfen auf dem alten Abbild mit migrierter Datenbank: Anmeldung, neuer Versand über die Verwaltung
[13:56:08] Erwartet: Befehle im alten Abbild lehnen ab: 2026-12-07T12:56:08.065981Z ERROR newsletter: Abbruch: Datenbank: migration 14 was previously applied but is missing in the resolved migrations
[13:56:08] Rückweg läuft: 6 Kontakte, 5 Newsletter, 9 versendet, 0 offen
[13:56:08] Erneutes Update
[13:56:50] Prüfen nach erneutem Update: Mailserver unverändert, Entwurf aus dem Rückweg geht raus
[13:56:51] Erneut aktualisiert: 6 Kontakte, 5 Newsletter, 12 versendet, 0 offen
[13:56:51] Aufräumen nach bestandener Test-Mail wie in der Anleitung: altes Secret smtp_pass entfernen
[13:57:30] Ohne altes Secret läuft der Stack weiter: 6 Kontakte, 5 Newsletter, 12 versendet, 0 offen
[13:57:30] UPDATE-PROBE GRÜN (swarm)
```

## Vorher rot (Stand `d9e9c3d`)

### Swarm: Passwort des Postausgangs ging beim Update verloren

```text
[13:35:36] Update-Probe swarm: ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 -> newsletter-rs-update:neu (arm64)
[13:35:36] Swarm: Wegwerf-Swarm newsletter-rs-update-swarm
[13:36:20] Installation Stand df20f23 mit dem alten setup.sh
[13:37:07] Altdaten: 3 angemeldete Empfänger, 1 unbestätigter, 1 fertiger Versand, 1 Versand an der Tagesgrenze, 1 Entwurf
[13:37:10] Altstand: 4 Kontakte, 3 Newsletter, 4 versendet, 2 offen
[13:37:10] Update mit dem neuen Checkout: update.sh --dry-run, dann update.sh --tag sha-0000neu --yes (keine Handarbeit)
==> Update ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 -> ghcr.io/magicalwig34653/newsletter-rs:sha-0000neu
==> Änderungsliste (CHANGELOG.md im neuen Abbild)
==> Backup der Datenbank vor dem Update
==> Secret newsletter_encryption_key fehlt (Update vom alten Stand): wird einmal neu erzeugt (openssl rand -base64 32)
==> Migrationsjob newsletter_migrate mit sha-0000neu (DB-Sperre)
==> Stack rollierend aktualisieren (start-first, Swarm rollt bei Fehler zurück)
==> Bereitschaft prüfen (/ready über den Healthcheck)
    bereit: 1/1 Repliken auf sha-0000neu
==> fertig: sha-0000neu (Rückweg auf sha-df20f23: /var/folders/fv/g68cb08n70qg4kf8hl3tzl0c0000gn/T/tmp.9u1TYHZaw0/srv/newsletter/deploy/swarm/update.sh --rollback)
[13:37:57] Prüfen: Daten, übernommener Mailserver, Anmeldung, Weiterversand
[13:37:58] Mailserver: 172.17.0.5|1025|required|Praxis am Beispielweg|newsletter@example.test|100|1000|4|1|postausgang|PASSWORT FEHLT
[13:37:58] FEHLER: Übernahme falsch, erwartet 172.17.0.5|1025|none|Praxis am Beispielweg|newsletter@example.test|100|1000|4|1|postausgang|Passwort verschlüsselt
```

### Compose: das alte Abbild startete nach dem Update nicht mehr (Rückweg)

```text
[13:40:05] Update-Probe compose: ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 -> newsletter-rs-update:neu (arm64)
[13:40:05] Compose: Installation Stand df20f23 (ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23)
[13:40:12] Altdaten: 3 angemeldete Empfänger, 1 unbestätigter, 1 fertiger Versand, 1 Versand an der Tagesgrenze, 1 Entwurf
[13:40:15] Altstand: 4 Kontakte, 3 Newsletter, 4 versendet, 2 offen
[13:40:15] Update ohne Schlüssel: muss vor jeder Änderung abbrechen
    error while interpolating services.app.environment.NEWSLETTER_ENCRYPTION_KEY: required variable NEWSLETTER_ENCRYPTION_KEY is missing a value: NEWSLETTER_ENCRYPTION_KEY fehlt in .env - Wert mit 'openssl rand -base64 32' erzeuge
[13:40:15] Update mit Schlüssel (eine Zeile in .env wie in der Anleitung)
[13:40:17] Prüfen: Daten, übernommener Mailserver, Anmeldung, Weiterversand
[13:40:17] Mailserver: mailpit|1025|required|Praxis am Beispielweg|newsletter@example.test|100|1000|4|1|postausgang|Passwort verschlüsselt
[13:40:18] Neuer Stand läuft: 5 Kontakte, 3 Newsletter, 6 versendet, 0 offen
[13:40:18] Rückweg: nur .env (alter Tag, NEWSLETTER_MIGRATE_ON_START=aus), Checkout bleibt
[13:41:51] FEHLER: /ready antwortet nicht (Rückweg)
```


## Mandanten Stufe 2 (10.12.2026, Stand nach Merge von main)

Gleiche Probe (`scripts/update-probe.sh compose` und `swarm`, Altdaten von `df20f23`), jetzt gegen den Baum mit Migration
0020. Neu geprüft nach dem Update: genau ein Kunde „Standard“, alle Empfänger gehören ihm, jede Person ist dort
Mitglied; auf dem alten Abbild steht die Datenbank auf Stand 20. Beide Läufe grün (`UPDATE-PROBE GRÜN (compose)`
13:34, `UPDATE-PROBE GRÜN (swarm)` 13:38; Daten vorher/nachher: 4 → 5 Kontakte, 3 Newsletter, Mailserver übernommen).

## Stufe E (Rechte je Newsletter, 11.12.2026): bestehende Gruppen sehen weiter alle Newsletter

`newsletter_pruefen` (nach dem Update und nach Rückweg samt erneutem Update) prüft zusätzlich:
keine Gruppe hat `alle_newsletter <> 1`, `gruppe_newsletter` ist leer, „Verwaltung“ und „Adresspflege“ gelten weiter für
alle Newsletter. Die Tabelle und die Spalte kommen aus Migration `0021` (Stufe B); Stufe E braucht keine weitere
Migration, die Vorgabe „alle Newsletter“ trägt den Bestand. Die Probe erwartete außerdem fest Migration 21 und scheiterte
seit `0022`; sie vergleicht jetzt mit der höchsten Migrationsnummer im Repo.

### Compose

```text
[09:37:49] Update-Probe compose: ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 -> newsletter-rs-update:neu (arm64)
[09:38:01] Newsletter 1: Prüfzahlen nach dem Update
[09:38:04] Neuer Stand läuft: 7 Kontakte, 3 Newsletter, 6 versendet, 0 offen
[09:38:06] Rückweg läuft: 8 Kontakte, 5 Newsletter, 9 versendet, 0 offen
[09:38:06] Newsletter 1: Prüfzahlen nach Rückweg und erneutem Update
[09:38:08] Erneut aktualisiert: 8 Kontakte, 5 Newsletter, 12 versendet, 0 offen
[09:38:08] UPDATE-PROBE GRÜN (compose)
```

### Swarm

```text
[09:38:13] Update-Probe swarm: ghcr.io/magicalwig34653/newsletter-rs:sha-df20f23 -> newsletter-rs-update:neu (arm64)
[09:40:25] Newsletter 1: Prüfzahlen nach dem Update
[09:40:27] Neuer Stand läuft: 7 Kontakte, 3 Newsletter, 6 versendet, 0 offen
[09:41:07] Rückweg läuft: 8 Kontakte, 5 Newsletter, 9 versendet, 0 offen
[09:41:50] Newsletter 1: Prüfzahlen nach Rückweg und erneutem Update
[09:41:52] Erneut aktualisiert: 8 Kontakte, 5 Newsletter, 12 versendet, 0 offen
[09:42:31] UPDATE-PROBE GRÜN (swarm)
```

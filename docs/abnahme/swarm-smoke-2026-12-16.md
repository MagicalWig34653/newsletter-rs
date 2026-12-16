# Swarm-Smoke mit Standardwerten, 16.12.2026 (Karte 6FCA7229, Abweichung D2)

Stand: Branch auf main 9c4ae24, Abbild lokal gebaut (arm64), `scripts/swarm-smoke.sh`, Wegwerf-Swarm. Ergebnis:
**SMOKE GRÜN**, 1176 s.

- **Standardlauf** (Schritte 1–6): `setup.sh --yes` nur mit `--public-url`, `--db-host`, `--db-password-file` (`--tag` setzt
  das Abbild unter Test ein). Die `.env` weicht nur in diesen Angaben und im Stand von der Vorlage ab; vorher schlug
  genau diese Prüfung fehl (Sicherungsbefehl, Report-/Test-Adressen und Proxy-Netze standen darin).
- **Zweiter Lauf** (Schritt 6b): neue Erstinstallation mit abweichendem Port, zwei Replikas, Website-Anbindung,
  Sicherungsbefehl und `--admin-email`.

Roter Lauf (Prüfung im alten Skript):

```
[07:49:36 + 84s] FEHLER: Standardlauf ändert mehr als die Pflichtangaben: DB_HOST DB_PASSWORD_SECRET NEWSLETTER_BACKUP_COMMAND NEWSLETTER_IMAGE_TAG NEWSLETTER_IMAGE_TAG_PREVIOUS NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_PUBLIC_URL NEWSLETTER_REPORT_TO NEWSLETTER_TRUSTED_PROXIES 
```

Grüner Lauf:

```
[07:58:24 +  0s] Swarm-Smoke, Abbild newsletter-rs:abnahme-6fca (arm64), Host Darwin arm64
[07:59:15 + 51s] Swarm bereit (Knoten 172.17.0.14, Docker 29.10.1)
[07:59:58 + 94s] Test-MariaDB und Mailpit laufen (eigener Stack newsletter-test)
[07:59:58 + 94s] 1. Trockenlauf der Erstinstallation (setup.sh --dry-run)
[07:59:59 + 95s] Trockenlauf ändert nichts
[07:59:59 + 95s] 1b. Erstinstallation mit falschem DB-Passwort: die Verbindungsprüfung hält vor dem Anlegen an
[08:00:00 + 96s] falsches Passwort: Abbruch, keine .env, keine Secrets
[08:00:00 + 96s] 2. Erstinstallation sha-aaaaaaa (setup.sh --yes)
[08:00:17 +113s] Stack läuft: newsletter_app 1/1 ghcr.io/magicalwig34653/newsletter-rs:sha-aaaaaaa;newsletter_migrate 0/0 ghcr.io/magicalwig34653/newsletter-rs:sha-aaaaaaa;
[08:00:17 +113s] 3. Über den veröffentlichten Port http://127.0.0.1:34993: /ready, Anmeldung bis zur Bestätigungs-Mail, Leser-IP
[08:00:29 +125s] Bestätigungs-Mail an swarm-smoke-1797408020@example.test liegt in Mailpit
[08:00:29 +125s] Leser-IP 203.0.113.7 gespeichert (Proxy-Netz ingress 10.0.0.0/24)
[08:00:29 +125s] Website-Anbindung aus (Standard)
[08:00:29 +125s] 4. Einstellungen ändern (settings.sh --set) und neu ausrollen (update.sh --redeploy)
[08:01:18 +174s] Neue Werte laufen (1 Replik, fest)
[08:01:25 +181s] Sperre: zweiter Lauf und unerreichbarer Docker brechen ab, .env unverändert
[08:01:25 +181s] 5. Update auf sha-bbbbbbb und Rückweg
[08:02:50 +266s] Update und Rückweg grün
[08:02:50 +266s] 6. healthcheck.sh, Einladung bis zur ersten Anmeldung und Test-Mail (Browser-E2E), admin.sh
[08:06:15 +471s] Von null: Einrichtungslink aus admin.sh, Passkey, Einladung per Mail, erste Anmeldung der eingeladenen Person, Test-Mail: grün
[08:06:15 +471s] 6b. Zweiter Lauf: Erstinstallation mit Sonderwerten
[08:07:36 +552s] Sonderwerte: Port 38092, 2 Replikas, Website-Anbindung an, Sicherung vor Installation und Update, Einrichtungslink
[08:07:36 +552s] 7. Bestand 6f02386: ganze Datenbank-Adresse mit ssl-mode=required als Secret
[08:07:53 +569s] alter Stand mit Standardwerten: error occurred while attempting to establish a TLS connection: TLS upgrade required by connect options but SQLx was buil
[08:08:52 +628s] umgestellt und bereit auf ghcr.io/magicalwig34653/newsletter-rs:sha-bbbbbbb; Passwort nirgends in Ausgabe, .env oder Logs
[08:08:52 +628s] Bestand: Versandbericht, Prüfadressen und Proxy-Netz bleiben in .env und kommen in der App an
[08:09:31 +667s] Rückweg: altes Abbild sha-6f02386 läuft und ist bereit
[08:10:22 +718s] falsches Passwort: Abbruch am Migrationsjob, App läuft weiter
[08:11:13 +769s] Datenbank per settings.sh geändert, App bereit
[08:15:17 +1013s] 5x DB-Änderung mit je zwei Ausrollen hintereinander: alle grün, App bereit
[08:15:17 +1013s] 8. Zweiter Node: eigener Dienst und eigener Port, Ausfall mit Ersatz, Rückkehr, Replikas, Rückweg
[08:15:48 +1044s] bevorzugter Dienst fest auf dem Node: app [   1 7deae118ff56 ] app-bevorzugt [   1 smoke-zwei ]
[08:15:48 +1044s] allgemeiner Dienst auf dem anderen Node: app [   1 7deae118ff56 ] app-bevorzugt [   1 smoke-zwei ]
[08:15:49 +1045s] zwei Dienste: app-bevorzugt (Port 38091) auf smoke-zwei, app (Port 38090) auf 7deae118ff56, beide bereit
[08:15:49 +1045s] healthcheck.sh prüft beide Dienste
[08:16:19 +1075s] Manager ohne App (nur der bevorzugte Dienst auf dem zweiten Node): app [] app-bevorzugt [   1 smoke-zwei ]
[08:16:22 +1078s] admin.sh vom Manager ohne lokale App: Einrichtungslink, Einmal-Dienst wieder entfernt
[08:16:59 +1115s] allgemeiner Dienst wieder auf dem anderen Node: app [   1 7deae118ff56 ] app-bevorzugt [   1 smoke-zwei ]
[08:17:14 +1130s] Node ausgefallen, bevorzugter Dienst ohne Replik: app [   1 7deae118ff56 ] app-bevorzugt []
[08:17:16 +1132s] Ausfall: bevorzugter Port tot, allgemeiner Port antwortet (Ersatz), healthcheck.sh meldet es
[08:17:41 +1157s] Node zurück, bevorzugter Dienst wieder dort: app [   1 7deae118ff56 ] app-bevorzugt [   1 smoke-zwei ]
[08:17:55 +1171s] bevorzugter Dienst zweimal auf dem Node: app [   2 7deae118ff56 ] app-bevorzugt [   2 smoke-zwei ]
[08:17:55 +1171s] allgemeiner Dienst zweimal auf dem anderen Node: app [   2 7deae118ff56 ] app-bevorzugt [   2 smoke-zwei ]
[08:17:58 +1174s] wieder nur der allgemeine Dienst mit einer Replik: app [   1 7deae118ff56 ] app-bevorzugt []
[08:18:00 +1176s] Port 38091 antwortet nach dem Rückweg nicht mehr: app [   1 7deae118ff56 ] app-bevorzugt []
[08:18:00 +1176s] SMOKE GRÜN (arm64)
```

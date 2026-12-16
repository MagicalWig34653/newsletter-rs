# Swarm-Smoke mit Standardwerten, 16.12.2026 (Karte 6FCA7229)

Stand: main 9aaedbd, Abbild lokal gebaut (arm64), `scripts/swarm-smoke.sh` ohne Schalter, Wegwerf-Swarm. Ergebnis: **SMOKE GRÜN**, 964 s, Schritte 1–8 (setup.sh bis Betrieb, Update/Rückweg, Bestand, zweiter Node). Keine Fehlstellen gefunden; einzige Warnung ist die erwartete `http`-Adresse im Probelauf.

```
[03:56:49 +  0s] Swarm-Smoke, Abbild newsletter-rs:abnahme (arm64), Host Darwin arm64
[03:57:25 + 36s] Swarm bereit (Knoten 172.17.0.10, Docker 29.10.1)
[03:57:34 + 45s] Test-MariaDB und Mailpit laufen (eigener Stack newsletter-test)
[03:57:34 + 45s] 1. Trockenlauf der Erstinstallation (setup.sh --dry-run)
[03:57:35 + 46s] Trockenlauf ändert nichts
[03:57:35 + 46s] 1b. Erstinstallation mit falschem DB-Passwort: die Verbindungsprüfung hält vor dem Anlegen an
[03:57:35 + 46s] falsches Passwort: Abbruch, keine .env, keine Secrets
[03:57:35 + 46s] 2. Erstinstallation sha-aaaaaaa (setup.sh --yes)
[03:57:44 + 55s] Stack läuft: newsletter_app 1/1 ghcr.io/magicalwig34653/newsletter-rs:sha-aaaaaaa;newsletter_migrate 0/0 ghcr.io/magicalwig34653/newsletter-rs:sha-aaaaaa
[03:57:44 + 55s] 3. Über den veröffentlichten Port http://127.0.0.1:34950: /ready, Anmeldung bis zur Bestätigungs-Mail, Leser-IP
[03:57:49 + 60s] Bestätigungs-Mail an swarm-smoke-1797393468@example.test liegt in Mailpit
[03:57:49 + 60s] Leser-IP 203.0.113.7 gespeichert (Proxy-Netz ingress 10.0.0.0/24)
[03:57:49 + 60s] Website-Anbindung aktiv, ohne Signatur abgewiesen
[03:57:49 + 60s] 4. Einstellungen ändern (settings.sh --set) und neu ausrollen (update.sh --redeploy)
[03:58:32 +103s] Neue Werte laufen (1 Replik, fest)
[03:58:32 +103s] 5. Update auf sha-bbbbbbb und Rückweg
[03:59:56 +187s] Update und Rückweg grün
[03:59:56 +187s] 6. healthcheck.sh, Einladung bis zur ersten Anmeldung und Test-Mail (Browser-E2E), admin.sh
[04:02:50 +361s] Von null: Einrichtungslink aus setup.sh, Passkey, Einladung per Mail, erste Anmeldung der eingeladenen Person, Test-Mail: grün
[04:02:50 +361s] 7. Bestand 6f02386: ganze Datenbank-Adresse mit ssl-mode=required als Secret
[04:03:02 +373s] alter Stand mit Standardwerten: error occurred while attempting to establish a TLS connection: TLS upgrade required by connect options but SQLx was buil
[04:03:49 +420s] umgestellt und bereit auf ghcr.io/magicalwig34653/newsletter-rs:sha-bbbbbbb; Passwort nirgends in Ausgabe, .env oder Logs
[04:04:26 +457s] Rückweg: altes Abbild sha-6f02386 läuft und ist bereit
[04:05:15 +506s] falsches Passwort: Abbruch am Migrationsjob, App läuft weiter
[04:06:04 +555s] Datenbank per settings.sh geändert, App bereit
[04:10:02 +793s] 5x DB-Änderung mit je zwei Ausrollen hintereinander: alle grün, App bereit
[04:10:02 +793s] 8. Zweiter Node: eigener Dienst und eigener Port, Ausfall mit Ersatz, Rückkehr, Replikas, Rückweg
[04:10:33 +824s] bevorzugter Dienst fest auf dem Node: app [   1 98acef0f6787 ] app-bevorzugt [   1 smoke-zwei ]
[04:10:33 +824s] allgemeiner Dienst auf dem anderen Node: app [   1 98acef0f6787 ] app-bevorzugt [   1 smoke-zwei ]
[04:10:33 +824s] zwei Dienste: app-bevorzugt (Port 38091) auf smoke-zwei, app (Port 38090) auf 98acef0f6787, beide bereit
[04:10:34 +825s] healthcheck.sh prüft beide Dienste
[04:11:04 +855s] Manager ohne App (nur der bevorzugte Dienst auf dem zweiten Node): app [] app-bevorzugt [   1 smoke-zwei ]
[04:11:07 +858s] admin.sh vom Manager ohne lokale App: Einrichtungslink, Einmal-Dienst wieder entfernt
[04:11:43 +894s] allgemeiner Dienst wieder auf dem anderen Node: app [   1 98acef0f6787 ] app-bevorzugt [   1 smoke-zwei ]
[04:12:00 +911s] Node ausgefallen, bevorzugter Dienst ohne Replik: app [   1 98acef0f6787 ] app-bevorzugt []
[04:12:01 +912s] Ausfall: bevorzugter Port tot, allgemeiner Port antwortet (Ersatz), healthcheck.sh meldet es
[04:12:27 +938s] Node zurück, bevorzugter Dienst wieder dort: app [   1 98acef0f6787 ] app-bevorzugt [   1 smoke-zwei ]
[04:12:45 +956s] bevorzugter Dienst zweimal auf dem Node: app [   2 98acef0f6787 ] app-bevorzugt [   2 smoke-zwei ]
[04:12:46 +957s] allgemeiner Dienst zweimal auf dem anderen Node: app [   2 98acef0f6787 ] app-bevorzugt [   2 smoke-zwei ]
[04:12:51 +962s] wieder nur der allgemeine Dienst mit einer Replik: app [   1 98acef0f6787 ] app-bevorzugt []
[04:12:53 +964s] Port 38091 antwortet nach dem Rückweg nicht mehr: app [   1 98acef0f6787 ] app-bevorzugt []
[04:12:53 +964s] SMOKE GRÜN (arm64)
```

# Inventar Nachbesserung Deploy-Niveau (Stand 7.12.2026, nach dem Zusammenführen mit der Mailserver-Verwaltung)

Alle Bilder liegen hell und dunkel in `docs/bilder/deploy/` (`<name>-hell.png`, `<name>-dunkel.png`). Erzeugt von
`scripts/bilder-setup.sh` (Compose) und `scripts/bilder-swarm.sh` (echter Wegwerf-Swarm, Docker in Docker, keine Attrappe).
Alle Läufe nur mit Mailpit und Adressen unter example.test. Den Mailserver, den man sonst in der Verwaltung anlegt,
tragen die Bilder-Skripte direkt in die Datenbank ein.

## Compose (frische Installation, echter Start)
| Bild | Zeigt |
|---|---|
| compose-01…04 | Willkommen, Adresse, erste Person, Bestätigung |
| compose-05-fertig | Ende der Einrichtung: Einrichtungslink, Hinweis „Mailserver“, Proxy-Hinweis mit dem Port aus der .env |
| compose-06-healthcheck | Version und Abbild |
| compose-07-testmail-mailpit | Test-Mail nach Passkey-Anmeldung, in Mailpit |
| compose-08-update-zeilenmodus | Änderungsliste ohne Oberfläche, Frage [j/N] |
| compose-09-update-dialog | Bestätigung mit blätterbarer „Was ist neu“ (Breaking, Handgriffe, Neu) in einem Dialog |
| compose-10-update-fertig | Update fertig |
| compose-11-rollback-frage, compose-12-rollback-fertig | `update.sh --rollback` |
| compose-13-backup, compose-14-einstellungen | Sicherung, Einstellungen-Menü (ohne „Abbild und Stack“) |
| compose-15-restore-frage | Datenverlust-Warnung, Standard „Nein“ |
| compose-16-restore-abgebrochen, compose-17-restore-fertig | Abbruch und Zurückspielen |

Mitschnitt: `compose-e2e-anmeldung-testmail.txt`, `setup-compose-mitschnitt.txt`.

## Swarm (echt: setup, healthcheck, Login, Testmail, admin, update, Rückweg)
| Bild | Zeigt |
|---|---|
| swarm-01…06 | Willkommen, Adresse, Datenbank (Server, Passwort), erste Person, Bestätigung |
| swarm-07-fertig | Setup bis zum laufenden Stack, Einrichtungslink; Secrets mit Erklärung |
| swarm-08-healthcheck, swarm-10-admin | healthcheck.sh, admin.sh |
| swarm-09-testmail-mailpit | Test-Mail an chef@example.test nach Passkey-Anmeldung |
| swarm-11-update-dialog, swarm-12-update-fertig | Update mit Änderungsliste im Dialog |
| swarm-13-rollback-frage, swarm-14-rollback-fertig | Rückweg |

Mitschnitt: `swarm-e2e-anmeldung-testmail.txt`, `setup-swarm-mitschnitt.txt`.

## Bekannte Lücke
Der Swarm läuft auf einem Knoten mit lokal gebautem Abbild: Docker meldet „image could not be accessed on a registry“
(erwartet, kein Fehler). Die Warnung steht auch in swarm-07-fertig.

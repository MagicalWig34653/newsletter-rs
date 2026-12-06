# Inventar Nachbesserung Deploy-Niveau (6.12.2026, Branch k6/deploy-niveau)

Alle Bilder liegen hell und dunkel in `docs/bilder/deploy/` (`<name>-hell.png`, `<name>-dunkel.png`). Erzeugt von
`scripts/bilder-setup.sh` (Compose) und `scripts/bilder-swarm.sh` (echter Wegwerf-Swarm, Docker in Docker, keine Attrappe).
Alle Läufe nur mit Mailpit und Adressen unter example.test.

## Compose (frische Installation, echter Start)
| Bild | Zeigt |
|---|---|
| compose-01…05 | Willkommen, Adresse, Postausgang, Verwalter, Bestätigung |
| compose-06-fertig | Ende der Einrichtung: Einrichtungslink, Proxy-Hinweis mit dem Port aus der .env (18080) |
| compose-smtp-01…04 | Postausgang mit Anmeldung: Server, Benutzer, Passwort, fertig (Titel „2 von 3 · Teil“) |
| compose-07-healthcheck | Version und Abbild |
| compose-08-update-zeilenmodus | Änderungsliste ohne Oberfläche, Frage [j/N] |
| compose-09-update-dialog | Bestätigung MIT blätterbarer „Was ist neu“ (Breaking, Handgriffe, Neu) in einem Dialog |
| compose-10-update-fertig | Update fertig |
| compose-11-rollback-frage, compose-12-rollback-fertig | `update.sh --rollback` |
| compose-12-testmail-mailpit | Test-Mail nach Passkey-Anmeldung, in Mailpit |
| compose-13-backup, compose-14-einstellungen | Sicherung, Einstellungen-Menü (ohne „Abbild und Stack“) |
| compose-15-restore-frage | Datenverlust-Warnung, Standard „Nein“ |
| compose-16-restore-abgebrochen, compose-17-restore-fertig | Abbruch und Zurückspielen |
Mitschnitt: `compose-e2e-anmeldung-testmail.txt`, `setup-compose-mitschnitt.txt`.

## Swarm (echt: setup, healthcheck, admin, Login, Testmail, update, Rückweg)
| Bild | Zeigt |
|---|---|
| swarm-01…07 | Masken bis zur Bestätigung |
| swarm-08-fertig | Setup bis zum laufenden Stack, Einrichtungslink; Website-Secrets mit Erklärung („Platzhalter, Website-Anbindung aus“) |
| swarm-smtp-01…04 | Postausgang mit Benutzer und Passwort |
| swarm-09-healthcheck, swarm-10-admin | healthcheck.sh, admin.sh |
| swarm-13-testmail-mailpit | Test-Mail an chef@example.test nach Passkey-Anmeldung |
| swarm-11-update-dialog, swarm-12-update-fertig | Update mit Änderungsliste im Dialog (Breaking, Handgriffe, Neu) |
| swarm-14-rollback-frage, swarm-15-rollback-fertig | Rückweg |
Mitschnitt: `swarm-e2e-anmeldung-testmail.txt`, `setup-swarm-mitschnitt.txt`.

## Bekannte Lücke
Der Swarm läuft auf einem Knoten mit lokal gebautem Abbild: Docker meldet „image could not be accessed on a registry“
(erwartet, kein Fehler). Die Warnung steht auch in swarm-08-fertig.

## Kollisionsnotiz Versand 7.12. (Karte EF49591A)
`.github/workflows/deploy-branch.yml` aktualisiert den Branch `deploy` nur bei einem Push auf `main`. Der Server
(Kubus) checkt `deploy` aus, `origin/deploy` steht unverändert auf 523d024 (Stand 6.12.). Solange k6/deploy-niveau
nicht nach `main` gemerged ist, ändert sich am Server-Checkout nichts. **Nicht vor dem Versand am 7.12. nach `main`
mergen**, sonst bekommt der Server beim nächsten `git pull` neue Skripte mitten im Versandtag. Merge erst nach Linos Review.

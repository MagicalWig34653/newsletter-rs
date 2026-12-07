# Fragen bei der Einrichtung – mit Begründung

Stand 7.12.2026 (Karte 1EC18CA9). Grundsatz: Gefragt wird nur, was der Server nicht selbst wissen kann. Alles andere
hat einen Standard oder wird nach der ersten Anmeldung im Browser eingestellt. Bilder aller Masken: `docs/bilder/deploy/`, `docs/bilder/terminal/`
(`scripts/bilder-setup.sh` für Compose, `scripts/bilder-swarm.sh` für den echten Swarm; hell und dunkel).

## Compose (`deploy/compose/setup.sh`) – zwei Fragen

| # | Frage | Warum sie sein muss | Standard / später |
|---|---|---|---|
| 1 | Unter welcher Adresse ist der Newsletter erreichbar? | Aus ihr entstehen alle Links in den Mails und der Ursprung der Passkeys; der Server kennt sie nicht. | keiner; später `settings.sh` |
| 2 | E-Mail-Adresse der ersten Person mit Zugang | Ohne Zugang kann niemand die Verwaltung öffnen; es gibt kein Passwort, die Person bekommt einen Link zum Passkey. | leer = später mit `admin.sh` |

## Swarm (`deploy/swarm/setup.sh`) – eine Übersicht (Karte 322ED949)

| Punkt | Warum auf dem Server | Vorgabe |
|---|---|---|
| Stack, Abbild, Port | Docker braucht sie, bevor das Programm läuft. | `newsletter`, ghcr-Abbild, 38090 |
| Adresse | Links in Mails, Passkeys, Einrichtungslink | keine (Pflicht) |
| Proxy-Netze | Wem die Leser-IP geglaubt wird | leer |
| Datenbank (Server, Port, Name, Benutzer, Passwort, TLS) | Die MariaDB liegt außerhalb des Stacks. | Server und Passwort Pflicht |
| Schlüssel | Entschlüsselt die Geheimnisse in der Datenbank. | wird erzeugt |
| Superadmin | Ohne Zugang kommt niemand in die Verwaltung. | leer = später mit `admin.sh` |
| Erweitert | Ressourcen, Protokoll, Sicherung, Passkey-Domain, Importordner | alle mit Vorgabe |

## Bewusst nicht gefragt

| Angabe | Wo sie stattdessen steht |
|---|---|
| Postausgang, Absendername und -adresse, Versandgrenzen | Verwaltung → Mailserver, mit „Test-Mail an mich“ |
| Anmeldeseite, Versand, Bericht- und Prüfadressen, Foto-Quellen, Assistent, Website-Anbindung | Verwaltung → Einstellungen ([Tabelle](konzept/einstellungen.md)) |
| Datenbank-Passwörter (Compose), Schlüssel, Secrets | werden erzeugt (`.env` Modus 0600, nie in der Ausgabe) |
| Abbild-Stand | der Build hinter `latest` (oder `--tag`) |

Ohne Terminal gelten weiter alle Optionen (`--yes --domain … --db-host …`); getestet in `scripts/test-deploy-skripte.sh`.

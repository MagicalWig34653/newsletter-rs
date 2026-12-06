# Fragen bei der Einrichtung – mit Begründung

Stand 6.12.2026 (Karte 1EC18CA9). Grundsatz: Gefragt wird nur, was der Server nicht selbst wissen kann. Alles andere
hat einen Standard oder wird nach der ersten Anmeldung im Browser eingestellt. Bilder aller Masken: `docs/bilder/deploy/`
(`scripts/bilder-setup.sh` für Compose, `scripts/bilder-swarm.sh` für den echten Swarm; hell und dunkel).

## So wird gezählt

Die Anzeige „2 von 4“ zählt **Themen**, nicht Eingabefelder. Ein Thema hat mehrere Eingaben nur, wenn man es so wählt;
der Titel des Dialogs nennt dann den Teil („3 von 4 · Benutzer“). Auf dem Weg der meisten Installationen (Compose mit
Testmailserver, Swarm ohne Anmeldung am Postausgang) sind es genau 3 bzw. 5 Eingaben (Swarm: Adresse, Datenbank-Server,
Datenbank-Passwort, Postausgang, erste Person). Mit Zugangsdaten am Postausgang kommen **Benutzer und Passwort** hinzu
(Compose 5, Swarm 7 Eingaben). Passwörter werden einmal abgefragt (verdeckt): es sind vorhandene Zugangsdaten, kein neu
ausgedachtes Passwort, das man doppelt tippen müsste; ein Tippfehler zeigt sich beim Start. Bilder dazu:
`compose-smtp-*` und `swarm-smtp-*`.

## Compose (`deploy/compose/setup.sh`) – drei Themen

| # | Frage | Warum sie sein muss | Standard / später |
|---|---|---|---|
| 1 | Unter welcher Adresse ist der Newsletter erreichbar? | Aus ihr entstehen alle Links in den Mails und der Ursprung der Passkeys; der Server kennt sie nicht. | keiner; später `settings.sh` |
| 2 | Postausgang (SMTP-Server) | Ohne ihn geht keine Mail hinaus. Zum Ausprobieren `mailpit`. Leer = später einrichten. | leer: lokal, Warnung; Benutzer/Passwort nur bei Server mit Anmeldung |
| 3 | E-Mail-Adresse der ersten Person mit Zugang | Ohne Zugang kann niemand die Verwaltung öffnen; es gibt kein Passwort, die Person bekommt einen Link zum Passkey. | leer = später mit `admin.sh` |

## Swarm (`deploy/swarm/setup.sh`) – vier Themen

Wie oben, dazu: **Datenbank** (Host und Passwort des vorhandenen MariaDB-Benutzers; Name, Benutzer, Port, TLS haben
Standardwerte). Die MariaDB liegt außerhalb des Stacks, deshalb kann sie nicht erzeugt werden.

## Bewusst nicht gefragt

| Angabe | Wo sie stattdessen steht |
|---|---|
| Absendername | Verwaltung → Einstellungen (Fachangabe der Praxis, ändert sich ohne Neustart) |
| Absenderadresse | Standard `newsletter@<Adresse>`; sonst `settings.sh` (hängt am Postausgang) |
| Datenbank-Passwörter (Compose), Secrets | werden erzeugt (`.env` Modus 0600, nie in der Ausgabe) |
| Port, Grenzen, Bericht an, Test-Adressen, Proxys, Sicherung, Website-Schlüssel | Standardwerte; Optionen und `settings.sh` |
| Abbild-Stand | der Build hinter `latest` (oder `--tag`) |

Ohne Terminal gelten weiter alle Optionen (`--yes --domain … --db-host …`); getestet in `scripts/test-deploy-skripte.sh`.

# Fragen bei der Einrichtung – mit Begründung

Stand 7.12.2026 (Karte 1EC18CA9). Grundsatz: Gefragt wird nur, was der Server nicht selbst wissen kann. Alles andere
hat einen Standard oder wird nach der ersten Anmeldung im Browser eingestellt. Bilder aller Masken: `docs/bilder/deploy/`
(`scripts/bilder-setup.sh` für Compose, `scripts/bilder-swarm.sh` für den echten Swarm; hell und dunkel).

## So wird gezählt

Die Anzeige „2 von 3“ zählt **Themen**, nicht Eingabefelder: Compose hat zwei Themen mit zwei Eingaben, der Swarm drei
Themen mit acht Eingaben (die Datenbank hat sechs, der Titel des Dialogs nennt den Teil). Das Passwort
wird einmal verdeckt abgefragt: es ist ein vorhandenes Passwort, kein neu ausgedachtes.

## Compose (`deploy/compose/setup.sh`) – zwei Themen

| # | Frage | Warum sie sein muss | Standard / später |
|---|---|---|---|
| 1 | Unter welcher Adresse ist der Newsletter erreichbar? | Aus ihr entstehen alle Links in den Mails und der Ursprung der Passkeys; der Server kennt sie nicht. | keiner; später `settings.sh` |
| 2 | E-Mail-Adresse der ersten Person mit Zugang | Ohne Zugang kann niemand die Verwaltung öffnen; die Person bekommt einen Link und wählt dort Passwort oder Passkey (die erste Person: Passkey). | leer = später mit `admin.sh` |

## Swarm (`deploy/swarm/setup.sh`) – drei Themen

Wie oben, dazu: **Datenbank**, dieselben Fragen wie bei Todolino: Host, Port (Standard 3306), Name und Benutzer
(Standard `newsletter`), Name des Swarm-Secrets (Standard `<STACK>_db_password`) und das Passwort. Vor dem Anlegen
prüft das Skript die Anmeldung (`select 1` in einem Wegwerf-Container). Die MariaDB liegt außerhalb des Stacks,
deshalb kann sie nicht erzeugt werden.

## Bewusst nicht gefragt

| Angabe | Wo sie stattdessen steht |
|---|---|
| Postausgang, Absendername und -adresse, Versandgrenzen | Verwaltung → Mailserver, mit „Test-Mail an mich“ |
| Datenbank-Passwörter (Compose), Schlüssel, Secrets | werden erzeugt (`.env` Modus 0600, nie in der Ausgabe) |
| Port, Sicherung | Standardwerte; Optionen und `settings.sh` |
| Bericht an, Test-Adressen, Proxys, Website-Schlüssel | Optionen beim Einrichten; später in der Verwaltung |
| Abbild-Stand | der Build hinter `latest` (oder `--tag`) |

Ohne Terminal gelten weiter alle Optionen (`--yes --domain … --db-host …`); getestet in `scripts/test-deploy-skripte.sh`.

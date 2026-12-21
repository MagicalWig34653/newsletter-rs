# Konzept: Eigene Seite „Schutz vor Bots“

Karte 93BCF6BA, Stand 21.12.2026. Noch nichts gebaut: Die Bilder zeigen die echte Verwaltung mit Beispieldaten ohne Server.

## Worum es geht

- Heute steckt der Anmeldeschutz als Karte in den Einstellungen. Für alle Formulare gilt ein gemeinsamer Schalter, der
  Turnstile still überstimmt.
- Neu: ein eigener Menüpunkt **Verwaltung › Schutz vor Bots**. Die Karte in den Einstellungen verschwindet.
- Jedes Formular hat genau eines: **kein Bot-Schutz**, **Torwache** oder **Cloudflare Turnstile**.

## Deine vier Entscheidungen

| Frage | Vorschlag | Alternative |
|---|---|---|
| 1. Wo wählt man den Schutz je Formular? | Im Formular selbst (dort stehen auch Site Key und Secret Key). Die Seite „Schutz vor Bots“ zeigt alle Formulare und führt mit „Ändern“ direkt dorthin. | Auswahl direkt auf der Seite; die Turnstile-Schlüssel ziehen mit um. |
| 2. Eigene Sperrliste für IP-Adressen? | Ja. Torwache kann das noch nicht, der Kern bekäme die Funktion dazu. | Erst einmal nur Ausnahmen und öffentliche Listen. |
| 3. Öffentliche Listen (Tor, Spamhaus, Rechenzentren)? | Ja, aus. Wer sie einschaltet, macht nur die Aufgabe schwerer. Das Programm lädt sie täglich. | Weglassen. |
| 4. Verlauf nur als Zahlen je Tag und Grund? | Ja. Keine Einzeleinträge, keine IP-Adressen (Datenschutz). | Einzelne Abweisungen mit IP für 14 Tage speichern. |

## Überblick: was wurde angenommen, was abgewiesen und warum

![Überblick am Rechner, hell. Hier prüfen: Reichen Zahlen, Verlauf und Gründe?](bot-protection/overview-desktop-light.webp)

*Hier prüfen: Reichen Zahlen, Verlauf und Gründe?* Oben rechts lässt sich auf einen Eingang einschränken (Anmeldeseite,
Formulare mit Torwache, Formulare mit Turnstile, PHP-Bibliothek). Turnstile-Ergebnisse zählt das Programm künftig selbst mit.

Unter „Zahlen je Tag“ steht der Verlauf als Tabelle, je Tag mit dem häufigsten Grund.

![Überblick am Handy, dunkel](bot-protection/overview-phone-dark.webp)

## Formulare und Seiten

![Formulare und Seiten am Rechner, dunkel](bot-protection/forms-desktop-dark.webp)

*Hier prüfen: Sieht man auf einen Blick, welches Formular wie geschützt ist?* Rechts die beiden Anmeldeseiten (dort
gibt es nur Torwache an oder aus). Den alten Hauptschalter gibt es nicht mehr.

![Formulare und Seiten am Handy, hell](bot-protection/forms-phone-light.webp)

## Die Auswahl im Formular

![Formular bearbeiten am Handy, hell: Turnstile gewählt](bot-protection/choice-phone-light.webp)

*Hier prüfen: Ist die Wahl klar?* Die drei Möglichkeiten schließen sich aus. Die Schlüssel erscheinen nur bei Turnstile.

![Ohne Bestätigungs-Mail, dunkel](bot-protection/no-mail-phone-dark.webp)

*Hier prüfen: Passt die Sperre?* Ohne Bestätigungs-Mail ist ein Schutz Pflicht (Regel vom 21.12.). Bei reinem HTML-Code
bleibt dann nur Torwache, mit PHP-Bibliothek auch Turnstile.

## Empfindlichkeit (nur Torwache)

![Empfindlichkeit am Rechner](bot-protection/sensitivity-desktop-light.webp)

*Hier prüfen: Reichen drei Stufen plus „Eigene Werte“?* Je Eingangsweg: Anmeldeseite (Systemadresse, eigene Domain) und
Formulare. „Normal“ ist der heutige Stand. Die feste Mail-Grenze (200 je Stunde) wird nur angezeigt.

## IP-Adressen

![IP-Adressen am Rechner, dunkel](bot-protection/addresses-desktop-dark.webp)

*Hier prüfen: Sind „gesperrt“ und „Ausnahmen“ verständlich?*

## Was der Server künftig prüft

1. Jedes Formular speichert genau einen Wert: `none`, `torwache` oder `turnstile`. Zwei zugleich sind nicht speicherbar,
   weder in der Oberfläche noch per MCP.
2. Beim Absenden prüft der Server genau das Gewählte. Eine Antwort der anderen Prüfung zählt nicht.
3. Ohne Bestätigungs-Mail lehnt der Server „kein Bot-Schutz“ ab, bei HTML-Code auch Turnstile.
4. Die eigene Sperrliste gilt für alle Eingänge mit Torwache.
5. Sehen darf die Seite, wer die Einstellungen sehen darf; ändern, wer sie verwalten darf. Den Schutz im Formular ändert
   wie bisher, wer Formulare verwaltet.
6. Jede Änderung steht im Protokoll. MCP: `signup_protection` und `signup_protection_save` bekommen die neuen Felder,
   die Formular-Werkzeuge `bot_protection` statt `turnstile`.

## Umstieg ohne Überraschung

- Heute „Schutz für Formulare“ an: alle Formulare stehen danach auf Torwache.
- Sonst: Formulare mit Turnstile bleiben auf Turnstile, die übrigen auf „kein Bot-Schutz“.
- „PHP-Bibliothek ohne Formular“ (Anmeldungen ohne Formularnamen): behält das heutige Verhalten. Liegt noch der alte
  Turnstile-Schlüssel des Newsletters vor, steht Turnstile dort zusätzlich zur Wahl.
- Der eingebaute Code auf den Websites bleibt gültig; neu kopieren muss nur, wer die Wahl ändert.

## Weitere Zustände (in den Bildern geprüft)

Leer („Noch keine Zahlen“), Laden (Platzhalter), Ladefehler mit „Erneut versuchen“, nur Ansehen ohne Änderungsrecht,
eigene Domain noch nicht eingerichtet; alle Seiten hell und dunkel, Handy und Rechner.

## Technisch (für den Bau)

- Seite `/verwaltung/bot-protection`; `SignupProtectionCard.svelte` entfällt.
- `optin_ways.bot_protection` ersetzt `optin_ways.turnstile` (Migration mit den Regeln oben).
- Torwache-Kern: Grenzen und Ausnahmen kann er schon; Sperrliste fehlt, Listen-Abruf muss das Programm übernehmen.
- Die Formulare teilen sich weiter eine Torwache-Einbindung (`c<id>-forms`), damit eingebauter Code gültig bleibt.
  Deshalb gibt es Zahlen je Eingang, nicht je einzelnem Formular.
- Mockups neu erzeugen: siehe Kopf von `docs/konzept/bot-protection/mockups.mjs`.

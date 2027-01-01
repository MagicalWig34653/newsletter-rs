# Nach einer Störung nur an die nicht Erreichten noch einmal senden

Karte 8F648176 (1.1.2027), angenommen in der Variante „mit Haken“ und mit Karte ECA27C32 gebaut. Die Abschnitte „Was es
heute gibt“ und „Funde beim Prüfen“ beschreiben den Stand davor.

## Was es heute gibt

- Vorübergehende Fehler werden von selbst wiederholt: 4 Versuche, nach 1, 5 und 30 Minuten. Dauert die Störung
  länger als etwa 36 Minuten, bleiben die betroffenen Adressen „gescheitert“.
- Antwortet der Mailserver gar nicht oder lehnt er die Anmeldung ab, wartet der Versand.
- Anhalten und Fortsetzen erreicht nur die noch offenen Mails, nicht die gescheiterten.
- Nach dem Ende gibt es nur „Als neuen Entwurf übernehmen“. Dieser neue Entwurf geht an alle.

Nachgestellt mit einer lokalen Kopie, erfundenen Adressen und einem falschen Mailserver: 4 von 12 zugestellt,
5 abgewiesen, 2 unklar, 1 Adresse gibt es nicht.

## Vorschlag

Auf der Seite des fertigen Versands ein Knopf „An die N nicht Erreichten senden“. Kein neuer Versand und keine
neue Seite: dieselbe Mail, derselbe Bericht.

| Gruppe | Wann | Noch einmal senden |
|---|---|---|
| Sicher nicht angekommen | Mailserver hat ausdrücklich abgelehnt oder war nicht zu erreichen | ja, vorausgewählt |
| Unklar | Verbindung brach ab, keine oder eine unverständliche Antwort, im Zweifel immer | nur mit gesetztem Haken |
| Adresse funktioniert nicht | endgültig abgewiesen, zurückgekommen | nein |

- Vor dem Senden fragt ein Fenster nach. Der Haken für die Unklaren ist leer; darunter stehen ihre Adressen.
- Wer sich inzwischen abgemeldet hat oder gelöscht wurde, wird übersprungen.
- Wer schon zugestellt ist, bekommt nichts.
- Senden darf, wer heute einen Versand freigeben darf. Eine neue Test-Mail ist nicht nötig, der Text ist derselbe.
- Das Senden läuft wie gewohnt mit den Mengengrenzen. Wurde inzwischen der Mailserver geändert, gilt dieselbe
  Regel wie heute beim Fortsetzen.
- Für Assistenten dasselbe über die vorhandene Schnittstelle, mit derselben Rückfrage.
- „Einfach“: derselbe Knopf und dasselbe Fenster (hier nicht abgebildet).
- Der heutige Hinweis „Was tun?“ rückt unter die dritte Gruppe.

Zustände: Niemand gescheitert oder nur falsche Adressen: kein Knopf. Nur Unklare: Knopf „Unklare prüfen“, Senden
erst mit Haken. Ohne Recht: statt des Knopfs ein Satz, wer senden darf. Server noch gestört: Meldung im Fenster,
nichts wird gesendet; scheitert es erst beim Senden, erscheinen die Adressen wieder in der Liste. Laden und
Ladefehler: wie heute auf der Seite. Doppelklick: der Knopf sperrt, der Server nimmt nur einen Auftrag an.

## Funde beim Prüfen (auch ohne den Knopf zu beheben)

1. Bricht die Verbindung hart ab, nachdem die Mail schon übergeben war, zählt das als vorübergehend: Sie wird
   automatisch noch einmal geschickt (mögliche Doppelmail) und am Ende als „nicht rausgegangen“ gemeldet.
   Nachgestellt ist die gespeicherte Meldung `network error`; die Wiederholung folgt aus dem Code
   (`src/mailer.rs`, Einordnung der Fehler).
2. Lehnt der eigene Versandserver vorübergehend ab, steht im Bericht „Der Mailserver des Empfängers“.

## Für den Bau

Die Gruppe beim Scheitern an der Zustellung speichern, nicht aus dem Fehlertext raten. Alte Versände: nur
eindeutige Texte als „sicher“, alles andere als „unklar“. Je Gruppe ein E2E-Test mit dem falschen Mailserver.

## Deine Entscheidung

Sollen die Unklaren per Haken mitgeschickt werden können (Vorschlag, wie im Bild), oder immer ausgeschlossen sein?

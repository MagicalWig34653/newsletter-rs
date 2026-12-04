# Ablauf mit dem Assistenten (Mitschnitt)

Erzeugt mit `scripts/bilder-assistent.sh` gegen eine eigene MariaDB und Mailpit, nur Testadressen.
Die Sätze der Person sind Beispiele; die Antworten sind wörtlich die des Programms (`newsletter mcp`),
der Assistent gibt sie in eigenen Worten weiter.

**Person:** „Mach daraus einen Newsletter.“

`entwurf_speichern`:

> Entwurf 1 gespeichert. Als Nächstes eine Test-Mail senden.

**Person:** „Schick mir eine Test-Mail.“

Noch ohne Kontakte:

`test_mail_senden`:

> Test-Mail „[Test] Neuigkeiten aus der Beispielpraxis“ an pruefer@example.test verschickt. Achtung: Es gibt noch keine angemeldeten Kontakte; freigeben geht erst, wenn es welche gibt. Oben in der Test-Mail steht der Freigabe-Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an alle ausdrücklich verlangt und dir den Code nennt.

*(Dazwischen: Kontakte aus den erfundenen Testdateien importiert.)*

`test_mail_senden`:

> Test-Mail „[Test] Neuigkeiten aus der Beispielpraxis“ an pruefer@example.test verschickt. Bei Freigabe geht der Newsletter an 7 angemeldete Empfänger. Oben in der Test-Mail steht der Freigabe-Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an alle ausdrücklich verlangt und dir den Code nennt.

**Person:** „Ergänze „ab Januar“.“

`entwurf_speichern`:

> Entwurf 1 gespeichert. Als Nächstes eine Test-Mail senden.

**Person:** „An alle senden, Code 232750.“

`freigeben` (abgelehnt):

> Die aktuelle Fassung wurde noch nicht als Test-Mail verschickt. Erst eine Test-Mail senden; der Freigabe-Code steht in der Test-Mail.

`test_mail_senden`:

> Test-Mail „[Test] Neuigkeiten aus der Beispielpraxis“ an pruefer@example.test verschickt. Bei Freigabe geht der Newsletter an 7 angemeldete Empfänger. Oben in der Test-Mail steht der Freigabe-Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an alle ausdrücklich verlangt und dir den Code nennt.

**Person:** „Passt. An alle senden, Code 000000.“

`freigeben` (abgelehnt):

> Der Freigabe-Code passt nicht. Er steht oben in der letzten Test-Mail. Noch 4 Versuche möglich.

**Person:** „Vertippt, richtig ist 391513.“

`freigeben`:

> Newsletter 1 freigegeben für 7 angemeldete Empfänger. Der Versand läuft in Portionen im Hintergrund; den Stand zeigt das Werkzeug bericht, anhalten stoppt den Rest. Ist alles verschickt, kommt automatisch eine Rückmeldung per Mail an rueckmeldung@example.test.

**Person:** „Halt, stopp!“

`anhalten`:

> Versand von Newsletter 1 angehalten. Bereits verschickte Mails bleiben verschickt; der Rest wartet, bis fortsetzen aufgerufen wird.

`bericht`:

> Newsletter 1: angehalten. Gesendet: 0 von 7, wartend 7, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

**Person:** „Doch alles richtig, weiter.“

`fortsetzen`:

> Versand von Newsletter 1 läuft weiter.

*(Nach dem Versand kommt von selbst diese Mail:)*

> Guten Tag,
> 
> der Newsletter „Neuigkeiten aus der Beispielpraxis“ ist fertig verschickt.
> 
> Gesendet: 5 von 7
> Übersprungen (inzwischen abgemeldet): 0
> Nicht erreichbar: 2
> - carla@alt.example.test: Postfach gibt es nicht (Adresse vermutlich veraltet oder vertippt).
> - dirk@alt.example.test: Postfach gibt es nicht (Adresse vermutlich veraltet oder vertippt).
> 
> Was tun? Adressen lassen sich hier nicht von Hand eintragen oder ändern. Leser kommen über die Anmeldung auf der Website dazu: Wer den Newsletter mit einer anderen Adresse bekommen möchte, meldet sich dort damit an.
> 
> Diese Rückmeldung kommt automatisch vom Newsletter-System von Beispielpraxis.

**Person:** „Wie lief der Versand? (neues Gespräch, ohne Nummer)“

`newsletter_liste`:

> Die letzten Newsletter, neueste zuerst:
> - Nr. 1: „Neuigkeiten aus der Beispielpraxis“ – fertig verschickt, angelegt 04.12.2026 17:49 Uhr. Gesendet: 5 von 7, wartend 0, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 2.

`bericht`:

> Newsletter 1: fertig verschickt. Gesendet: 5 von 7, wartend 0, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 2.
> - carla@alt.example.test: Postfach gibt es nicht (Adresse vermutlich veraltet oder vertippt).
> - dirk@alt.example.test: Postfach gibt es nicht (Adresse vermutlich veraltet oder vertippt).
> Was tun? Adressen lassen sich hier nicht von Hand eintragen oder ändern. Leser kommen über die Anmeldung auf der Website dazu: Wer den Newsletter mit einer anderen Adresse bekommen möchte, meldet sich dort damit an.

**Person:** „Hier ist ein Foto von unserem neuen Wartebereich (Foto im Chat). Mach bitte einen Newsletter damit und schick mir eine Test-Mail.“

*(Das Foto liegt als Anhang im Chat; der Assistent gibt den Download-Link des Anhangs weiter.)*

`foto_uebernehmen`:

> Foto übernommen (1200 × 675 Pixel, ohne Aufnahmeort und Gerätedaten). Setz dieses html an die passende Stelle im HTML-Teil und speichere mit entwurf_speichern; danach eine neue Test-Mail: <img src="http://127.0.0.1:50927/fotos/86rJ8v3FKMXrdIG97yEDH8iPab8a3_vM-7QQZRCeODI.jpg" alt="Der neue Wartebereich mit gepolsterten Stühlen und Bildern an der Wand" width="600" height="337" style="display:block;width:100%;max-width:600px;height:auto;border:0">

*(Fehlerfall zum Vergleich: ein Link, der inzwischen abgelaufen ist.)*

`foto_uebernehmen` (abgelehnt):

> Der Link zum Foto ist abgelaufen oder ungültig. Hol dir aus dem Chat einen neuen Link zum Anhang und versuch es noch einmal.

`entwurf_speichern`:

> Entwurf 2 gespeichert. Als Nächstes eine Test-Mail senden.

`test_mail_senden`:

> Test-Mail „[Test] Unser neuer Wartebereich“ an pruefer@example.test verschickt. Bei Freigabe geht der Newsletter an 7 angemeldete Empfänger. Oben in der Test-Mail steht der Freigabe-Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an alle ausdrücklich verlangt und dir den Code nennt.

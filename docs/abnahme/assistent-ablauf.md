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

> Test-Mail „[Test] Neuigkeiten aus der Beispielpraxis“ an pruefer@example.test verschickt. Bei Freigabe geht der Newsletter an 5 angemeldete Empfänger. Oben in der Test-Mail steht der Freigabe-Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an alle ausdrücklich verlangt und dir den Code nennt.

**Person:** „Ergänze „ab Januar“.“

`entwurf_speichern`:

> Entwurf 1 gespeichert. Als Nächstes eine Test-Mail senden.

**Person:** „An alle senden, Code 006106.“

`freigeben` (abgelehnt):

> Die aktuelle Fassung wurde noch nicht als Test-Mail verschickt. Erst eine Test-Mail senden; der Freigabe-Code steht in der Test-Mail.

`test_mail_senden`:

> Test-Mail „[Test] Neuigkeiten aus der Beispielpraxis“ an pruefer@example.test verschickt. Bei Freigabe geht der Newsletter an 5 angemeldete Empfänger. Oben in der Test-Mail steht der Freigabe-Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an alle ausdrücklich verlangt und dir den Code nennt.

**Person:** „Passt. An alle senden, Code 514048.“

`freigeben`:

> Newsletter 1 freigegeben für 5 angemeldete Empfänger. Der Versand läuft in Portionen im Hintergrund; den Stand zeigt das Werkzeug bericht, anhalten stoppt den Rest. Ist alles verschickt, kommt automatisch eine Rückmeldung per Mail an rueckmeldung@example.test.

**Person:** „Halt, stopp!“

`anhalten`:

> Versand von Newsletter 1 angehalten. Bereits verschickte Mails bleiben verschickt; der Rest wartet, bis fortsetzen aufgerufen wird.

`bericht`:

> Newsletter 1: angehalten. Gesendet: 0 von 5, wartend 5, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

**Person:** „Doch alles richtig, weiter.“

`fortsetzen`:

> Versand von Newsletter 1 läuft weiter.

*(Nach dem Versand kommt von selbst diese Mail:)*

> Guten Tag,
> 
> der Newsletter „Neuigkeiten aus der Beispielpraxis“ ist fertig verschickt.
> 
> Gesendet: 5 von 5
> Übersprungen (inzwischen abgemeldet): 0
> Nicht erreichbar: 0
> 
> Diese Rückmeldung kommt automatisch vom Newsletter-System von Beispielpraxis.

**Person:** „Wie lief der Versand? (neues Gespräch, ohne Nummer)“

`newsletter_liste`:

> Die letzten Newsletter, neueste zuerst:
> - Nr. 1: „Neuigkeiten aus der Beispielpraxis“ – fertig verschickt, angelegt 03.12.2026 22:02. Gesendet: 5 von 5, wartend 0, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

`bericht`:

> Newsletter 1: fertig verschickt. Gesendet: 5 von 5, wartend 0, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

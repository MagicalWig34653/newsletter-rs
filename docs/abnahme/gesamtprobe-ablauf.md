# Gesamtprobe erste Stufe (Mitschnitt)

Erzeugt mit `scripts/gesamtprobe.sh` gegen den Stack aus `deploy/compose.beispiel.yml` (Programm, MariaDB, Mailpit).
Nur erfundene Adressen unter `example.test`; es geht keine Mail hinaus. Zeit in Sekunden seit Start des Laufs.

- `[+   2 s]` Stack läuft: app=healthy, db=healthy, mailpit=healthy
- `[+   2 s]` Programm meldet im Log den MCP-Endpunkt und keine Warnung zu Passkeys; /healthz 200.
- `[+   2 s]` Erster Verwalter angelegt; Einrichtungslink ausgegeben (60 Minuten, einmalig).
- `[+   4 s]` Passkey auf virtuellem Gerät eingerichtet, Verwaltung offen; zweites Öffnen des Links wird abgewiesen.
- `[+   5 s]` Abmelden und erneute Anmeldung mit dem Passkey funktionieren.
- `[+   6 s]` Assistent per OAuth verbunden (Passkey bestätigt); Werkzeuge: entwurf_speichern, test_mail_senden, freigeben, anhalten, fortsetzen, newsletter_liste, bericht, foto_uebernehmen, import_mailchimp.
- `[+   6 s]` Import mit Probelauf (nichts gespeichert) und danach mit Code gespeichert. Kontakte nach Status: cleaned=1, subscribed=9, unsubscribed=2
- `[+   8 s]` 4 Leser über /api/anmelden und /api/bestaetigen angemeldet; Willkommens-Mails liegen in Mailpit.
- `[+   8 s]` Leser-IP gespeichert wie vom Proxy gemeldet: web-lena@example.test=172.18.0.1, web-moritz@example.test=198.51.100.41, web-nora@example.test=198.51.100.42, web-oskar@example.test=198.51.100.43
- `[+   9 s]` Abmeldung per Link-Seite (web-moritz@example.test) und per One-Click aus dem Mailkopf (web-nora@example.test) wirkt.
- `[+   9 s]` Test-Mail an pruefer@example.test in Mailpit; Freigabe-Code 195554; nennt 11 Empfänger.
- `[+ 136 s]` Versandverlauf (Sekunden nach Freigabe → Mails an Abonnenten): 0 s → 0; 2 s → 4; 64 s → 8; 124 s → 11
- `[+ 136 s]` Grenze NEWSLETTER_SEND_PER_MINUTE=4: höchstens 4 Mails in 58 Sekunden; Versand insgesamt 121 s.
- `[+ 136 s]` Empfänger stimmen: alle Abonnenten (Import und Website) bekommen ihn, Abgemeldete, Bereinigte und die Prüfadresse nicht.
- `[+ 136 s]` Rückmeldung „Versand abgeschlossen: Neue Sprechzeiten ab Januar“ an rueckmeldung@example.test in Mailpit.
- `[+ 138 s]` Newsletter in der Datenbank im Zustand „done“; Bericht des Assistenten siehe unten.
- `[+ 138 s]` Zweite Freigabe derselben Fassung wird abgelehnt; keine Doppel-Mails.
- `[+ 156 s]` Bilder der Verwaltung (hell/dunkel, Desktop und Handy) und der Mailpit-Ansichten geschrieben.
- `[+ 158 s]` Log des Programms: 0 Zeilen mit WARN/ERROR.

## Zahlen

```json
{
  "importiert": "cleaned=1, subscribed=9, unsubscribed=2",
  "ips": "web-lena@example.test=172.18.0.1, web-moritz@example.test=198.51.100.41, web-nora@example.test=198.51.100.42, web-oskar@example.test=198.51.100.43",
  "empfaenger": 11,
  "portionen": [
    [
      0,
      0
    ],
    [
      2,
      4
    ],
    [
      64,
      8
    ],
    [
      124,
      11
    ]
  ],
  "spitze": 4
}
```

## Gespräch mit dem Assistenten (Werkzeug-Antworten wörtlich)

**Person:** „Importiere bitte die Mailchimp-Dateien angemeldet.csv, abgemeldet.csv und bereinigt.csv (Zeitzone Europe/Berlin).“

`import_mailchimp`:

> Import aus Mailchimp (Trockenlauf – nichts gespeichert)
> 
> Gelesene Zeilen:
>   angemeldet (angemeldet.csv): 10
>   abgemeldet (abgemeldet.csv): 2
>   bereinigt (bereinigt.csv): 1
> Neu angelegt: 12
>   angemeldet: 9
>   abgemeldet: 2
>   bereinigt: 1
> Geändert: 0
> Unverändert: 0
> Zusammengeführte Doppelte: 1
> Angemeldet ohne Bestätigungszeit: 1
> Nach Abmeldung hier neu angemeldet, deshalb aktiv geblieben: 0
> Übersprungene Zeilen: 0
> Angaben leer gelassen: 0
> 
> Trockenlauf – nichts gespeichert. Zum Speichern mit --ausfuehren wiederholen.
> 
> Zum Speichern nach Zustimmung der Person erneut aufrufen mit ausfuehren_code a04cab0d8dfa.

**Person:** „Das passt, bitte speichern.“

`import_mailchimp`:

> Import aus Mailchimp (gespeichert)
> 
> Gelesene Zeilen:
>   angemeldet (angemeldet.csv): 10
>   abgemeldet (abgemeldet.csv): 2
>   bereinigt (bereinigt.csv): 1
> Neu angelegt: 12
>   angemeldet: 9
>   abgemeldet: 2
>   bereinigt: 1
> Geändert: 0
> Unverändert: 0
> Zusammengeführte Doppelte: 1
> Angemeldet ohne Bestätigungszeit: 1
> Nach Abmeldung hier neu angemeldet, deshalb aktiv geblieben: 0
> Übersprungene Zeilen: 0
> Angaben leer gelassen: 0
> 
> Gespeichert.
> 

**Person:** „Mach daraus einen Newsletter: Betreff „Neue Sprechzeiten ab Januar“, ab Januar öffnen wir montags schon um 8 Uhr.“

`entwurf_speichern`:

> Entwurf 1 gespeichert. Als Nächstes eine Test-Mail senden.

**Person:** „Schick mir eine Test-Mail.“

`freigeben` (abgelehnt):

> Die aktuelle Fassung wurde noch nicht als Test-Mail verschickt. Erst eine Test-Mail senden; der Freigabe-Code steht in der Test-Mail.

`test_mail_senden`:

> Test-Mail „[Test] Neue Sprechzeiten ab Januar“ an pruefer@example.test verschickt. Bei Freigabe geht der Newsletter an 11 angemeldete Empfänger. Oben in der Test-Mail steht der Freigabe-Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an alle ausdrücklich verlangt und dir den Code nennt.

**Person:** „Passt. An alle senden, Code 195554.“

`freigeben`:

> Newsletter 1 freigegeben für 11 angemeldete Empfänger. Der Versand läuft in Portionen im Hintergrund; den Stand zeigt das Werkzeug bericht, anhalten stoppt den Rest. Ist alles verschickt, kommt automatisch eine Rückmeldung per Mail an rueckmeldung@example.test.

**Person:** „Wie weit ist der Versand?“

`bericht`:

> Newsletter 1: im Versand. Gesendet: 4 von 11, wartend 7, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

**Person:** „Wie lief der Versand?“

`newsletter_liste`:

> Die letzten Newsletter, neueste zuerst:
> - Nr. 1: „Neue Sprechzeiten ab Januar“ – fertig verschickt, angelegt 05.12.2026 04:31 Uhr. Gesendet: 11 von 11, wartend 0, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

`bericht`:

> Newsletter 1: fertig verschickt. Gesendet: 11 von 11, wartend 0, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

**Person:** „Noch mal an alle, Code 195554.“

`freigeben` (abgelehnt):

> Newsletter 1 ist schon freigegeben (fertig verschickt).

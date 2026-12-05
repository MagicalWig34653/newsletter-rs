# Gesamtprobe erste Stufe (Mitschnitt)

Erzeugt mit `scripts/gesamtprobe.sh` gegen den Stack aus `deploy/compose/compose.yaml` (Programm, MariaDB, Mailpit).
Nur erfundene Adressen unter `example.test`; es geht keine Mail hinaus. Zeit in Sekunden seit Start des Laufs.

- `[+   0 s]` Stand: Abbild ghcr.io/magicalwig34653/newsletter-rs@sha256:4c56875e9fee4f83f4af81204ace42318b8a175bbb7e94ecfbd4df66df3e7c50, Betriebsdateien und Skripte aus 6ddf4c7 (enthält origin/main 74dc8c6)
- `[+   0 s]` Stack läuft: app=healthy, db=healthy, mailpit=healthy
- `[+   0 s]` Programm meldet im Log den MCP-Endpunkt und keine Warnung zu Passkeys; /health und /ready 200.
- `[+   0 s]` Erster Verwalter angelegt; Einrichtungslink ausgegeben (60 Minuten, einmalig).
- `[+   1 s]` Passkey auf virtuellem Gerät eingerichtet, Verwaltung offen; zweites Öffnen des Links wird abgewiesen.
- `[+   2 s]` Abmelden und erneute Anmeldung mit dem Passkey funktionieren.
- `[+   3 s]` Assistent per OAuth verbunden (Passkey bestätigt); Werkzeuge: entwurf_speichern, test_mail_senden, freigeben, anhalten, fortsetzen, newsletter_liste, bericht, foto_uebernehmen, import_mailchimp.
- `[+   7 s]` Import über Verwaltung → Import (Weg A): ZIP nicht entpackt gewählt, Probelauf (nichts gespeichert, Seite zeigt je Status die Zahlen, „Nicht übernommen“ nennt nonsubscribed und SMS), danach gespeichert; ein ZIP mit unbekannter Datei bricht mit Meldung ab. Kontakte nach Status: cleaned=1, subscribed=9, unsubscribed=2
- `[+   7 s]` Weg B (`C run … app import mailchimp --zip`): zweiter Probelauf nach dem Import meldet Trockenlauf, neu angelegt 0.
- `[+  11 s]` 5 Leser angemeldet und bestätigt (3 über die Seite am Rechner hell, dunkel und auf dem Handy, 2 über /api/anmelden und /api/bestaetigen); Willkommens-Mails liegen in Mailpit.
- `[+  11 s]` Leser-IP gespeichert wie vom Proxy gemeldet (Endpunkt-Anmeldungen); Anmeldungen ohne Proxy-Kopf tragen die Adresse des Docker-Gateways: web-lena@example.test=172.18.0.1, web-moritz@example.test=198.51.100.41, web-nora@example.test=198.51.100.42, web-oskar@example.test=172.18.0.1, web-paula@example.test=172.18.0.1
- `[+  12 s]` Abmeldung per Link-Seite (web-moritz@example.test, web-paula@example.test) und per One-Click aus dem Mailkopf (web-nora@example.test) wirkt.
- `[+  12 s]` Test-Mail an pruefer@example.test in Mailpit; Freigabe-Code 354286; nennt 11 Empfänger.
- `[+ 135 s]` Versandverlauf (Sekunden nach Freigabe → Mails an Abonnenten): 0 s → 0; 2 s → 4; 61 s → 8; 122 s → 11
- `[+ 135 s]` Grenze NEWSLETTER_SEND_PER_MINUTE=4: höchstens 4 Mails in 58 Sekunden; Versand insgesamt 120 s.
- `[+ 135 s]` Empfänger stimmen: alle Abonnenten (Import und Website) bekommen ihn, Abgemeldete, Bereinigte und die Prüfadresse nicht.
- `[+ 135 s]` Rückmeldung „Versand abgeschlossen: Neue Sprechzeiten ab Januar“ an rueckmeldung@example.test in Mailpit.
- `[+ 136 s]` Newsletter in der Datenbank im Zustand „done“; Bericht des Assistenten siehe unten.
- `[+ 136 s]` Zweite Freigabe derselben Fassung wird abgelehnt; keine Doppel-Mails.
- `[+ 137 s]` Schutz in der Verwaltung: ohne Test-Mail ist „Freigeben und versenden“ gesperrt, mit falschem Code erscheint ein Hinweis; der Entwurf bleibt Entwurf, nichts geht an Abonnenten.
- `[+ 150 s]` Bilder der Verwaltung (hell/dunkel, Desktop und Handy) und der Mailpit-Ansichten geschrieben.
- `[+ 150 s]` Log des Programms: 0 Zeilen mit WARN/ERROR.

## Zahlen

```json
{
  "probelauf": "Import\n\nAdressen aus einem Mailchimp-Export übernehmen. Immer zuerst ein Probelauf, der nichts speichert.\n\n1. Dateien wählen\nZIP-Datei aus Mailchimp\nDatei wählen\nmailchimp.zip\n\nSo wählen, wie sie heruntergeladen wurde (nicht entpacken). Enthält alle Kontakte.\n\nStattdessen einzelne CSV-Dateien wählen\nUhrzeiten in den Dateien gelten für\nDeutschland\nÖsterreich\nSchweiz\nWeltzeit (UTC)\n\nMailchimp schreibt die Uhrzeit der Anmeldung ohne Angabe des Landes. Für eine Praxis in Deutschland stimmt „Deutschland“.\n\nAngemeldete ohne Nachweis der Bestätigung weglassen\nBei manchen Angemeldeten fehlt in Mailchimp der Zeitpunkt, an dem sie ihre Anmeldung per E-Mail bestätigt haben. Ohne Haken werden sie trotzdem übernommen.\nProbelauf\nImport ausführen\n2. Bericht\nProbelauf: Es wurde nichts gespeichert.\n\n13 Zeilen gelesen. Davon:\n\nNeu\n12\nkommen hinzu\nGeändert\n0\nStand wird angepasst\nUnverändert\n0\nschon so vorhanden\nDoppelt\n1\ndieselbe Adresse mehrmals, einmal gezählt\nÜbersprungen\n0\nunten mit Grund\nJe Status\nStatus\tIn den Dateien\tNeu\tGeändert\nAngemeldet\t10\t9\t0\nAbgemeldet\t2\t2\t0\nNicht mehr erreichbar\t1\t1\t0\n\nNewsletter bekommen nur Angemeldete. Abgemeldete und nicht mehr Erreichbare werden gespeichert, damit sie nicht wieder angeschrieben werden.\n\n1 angemeldete Person hat in Mailchimp keinen Nachweis der Bestätigung; sie ist oben mitgezählt und wird übernommen.\n\nNicht übernommen\nnonsubscribed_email_audience_export_f1e2d3c4b5.csv: nie für den Newsletter angemeldet (non-subscribed)\nSMS/sms_audience_export.csv: SMS-Daten",
  "importiert": "cleaned=1, subscribed=9, unsubscribed=2",
  "wegB": "Import aus Mailchimp (Trockenlauf – nichts gespeichert)\n\nGelesene Zeilen:\n  angemeldet (subscribed_email_audience_export_f1e2d3c4b5.csv): 10\n  abgemeldet (unsubscribed_email_audience_export_f1e2d3c4b5.csv): 2\n  bereinigt (cleaned_email_audience_export_f1e2d3c4b5.csv): 1\nNeu angelegt: 0\n  angemeldet: 0\n  abgemeldet: 0\n  bereinigt: 0\nGeändert: 0\nUnverändert: 12\nZusammengeführte Doppelte: 1\nAngemeldet ohne Bestätigungszeit: 1\nNach Abmeldung hier neu angemeldet, deshalb aktiv geblieben: 0\nNicht übernommen (Dateien im ZIP): 2\n  nonsubscribed_email_audience_export_f1e2d3c4b5.csv: nie für den Newsletter angemeldet (non-subscribed)\n  SMS/sms_audience_export.csv: SMS-Daten\nÜbersprungene Zeilen: 0\nAngaben leer gelassen: 0\n\nTrockenlauf – nichts gespeichert.\nZum Speichern mit --ausfuehren wiederholen.",
  "ips": "web-lena@example.test=172.18.0.1, web-moritz@example.test=198.51.100.41, web-nora@example.test=198.51.100.42, web-oskar@example.test=172.18.0.1, web-paula@example.test=172.18.0.1",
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
      61,
      8
    ],
    [
      122,
      11
    ]
  ],
  "spitze": 4
}
```

## Gespräch mit dem Assistenten (Werkzeug-Antworten wörtlich)

**Person:** „Mach daraus einen Newsletter: Betreff „Neue Sprechzeiten ab Januar“, ab Januar öffnen wir montags schon um 8 Uhr.“

`entwurf_speichern`:

> Entwurf 1 gespeichert. Als Nächstes eine Test-Mail senden.

**Person:** „Schick mir eine Test-Mail.“

`freigeben` (abgelehnt):

> Die aktuelle Fassung wurde noch nicht als Test-Mail verschickt. Erst eine Test-Mail senden; der Freigabe-Code steht in der Test-Mail.

`test_mail_senden`:

> Test-Mail „[Test] Neue Sprechzeiten ab Januar“ an pruefer@example.test verschickt. Bei Freigabe geht der Newsletter an 11 angemeldete Empfänger. Oben in der Test-Mail steht der Freigabe-Code. Freigeben erst, wenn die Person die Test-Mail gesehen hat, den Versand an alle ausdrücklich verlangt und dir den Code nennt.

**Person:** „Passt. An alle senden, Code 354286.“

`freigeben`:

> Newsletter 1 freigegeben für 11 angemeldete Empfänger. Der Versand läuft in Portionen im Hintergrund; den Stand zeigt das Werkzeug bericht, anhalten stoppt den Rest. Ist alles verschickt, kommt automatisch eine Rückmeldung per Mail an rueckmeldung@example.test.

**Person:** „Wie weit ist der Versand?“

`bericht`:

> Newsletter 1: im Versand. Gesendet: 4 von 11, wartend 7, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

**Person:** „Wie lief der Versand?“

`newsletter_liste`:

> Die letzten Newsletter, neueste zuerst:
> - Nr. 1: „Neue Sprechzeiten ab Januar“ – fertig verschickt, angelegt 05.12.2026 15:00 Uhr. Gesendet: 11 von 11, wartend 0, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

`bericht`:

> Newsletter 1: fertig verschickt. Gesendet: 11 von 11, wartend 0, übersprungen (inzwischen abgemeldet) 0, nicht erreichbar 0.

**Person:** „Noch mal an alle, Code 354286.“

`freigeben` (abgelehnt):

> Newsletter 1 ist schon freigegeben (fertig verschickt).

**Person:** „Mach noch einen Entwurf „Erinnerung Grippeimpfung“.“

`entwurf_speichern`:

> Entwurf 2 gespeichert. Als Nächstes eine Test-Mail senden.

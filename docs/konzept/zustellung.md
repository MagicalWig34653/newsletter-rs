# Zustellung: was angekommen ist und warum der Rest nicht

Stand 18.12.2026, Karte FBE7AD78. Gemeinsame Seite mit dem Zustellbarkeits-Check (Karte B4361309).
Nur Konzept; Beispielwerte unter `example.test`.

## 1. Was das Programm heute weiß

- Je Empfänger und Versand gibt es eine Zeile in `deliveries`: `pending`, `sending`, `sent`, `failed`, `skipped`,
  dazu der Fehlertext `last_error`.
- **`sent` heißt nur: der eigene Postausgang hat die Mail angenommen.** Ob das Postfach beim Empfänger sie nimmt,
  entscheidet sich danach.
- Lehnt der Postausgang sofort ab (5xx) oder ist er nach allen Versuchen nicht erreichbar, steht `failed`.
  `versand::grund_einfach` übersetzt den Text schon in einen Satz in Alltagssprache; Versandseite, Rückmeldungs-Mail,
  Einzelansicht und Assistent nutzen ihn.
- Die meisten Absagen („Postfach gibt es nicht“, „voll“, „als Spam abgelehnt“) kommen erst **später als eigene Mail**
  (Rückläufer) ins Postfach der Absenderadresse. Die liest heute niemand. Trotzdem sagt die Oberfläche
  „zugestellt“ und „Zustellquote“.

Die Frage der Karte lässt sich also nur beantworten, wenn das Programm die Rückläufer liest.

## 2. Die Seite „Zustellung“

Neuer Eintrag unter „Newsletter“ nach „Versände“, Recht `versand.lesen`, gefiltert nach den Newslettern der Person.

```
Zustellung
[Versand: „Dezember-Brief“, 17.12. ▾]

  196 von 200 ohne Fehlermeldung            Rückläufer zuletzt gelesen: vor 5 Minuten
  4 nicht angekommen · 0 übersprungen · 0 noch offen

  Warum nicht?
  2  Postfach gibt es nicht        anna@example.test, bernd@example.test
  1  Postfach ist voll             carla@example.test
  1  Als unerwünscht abgelehnt     dora@example.test

[Zustellbarkeit prüfen]  ← Platz für B4361309
```

- Jede Sendung zählt **genau einmal**: ohne Fehlermeldung, nicht angekommen (nach Grund), übersprungen, noch offen.
- Es gibt nie einen Beweis, dass eine Mail angekommen ist. Darum heißt es „ohne Fehlermeldung“, mit dem Satz
  „Rückläufer kommen meist in wenigen Minuten, manchmal erst nach Tagen.“
- Werden für einen Mailserver keine Rückläufer gelesen (nicht eingerichtet oder Fehler), steht dort
  „196 an den Postausgang übergeben“ und darunter, was fehlt. Nie eine Erfolgszahl, die nicht gedeckt ist.
- Die Gründe sind die vorhandenen aus `grund_einfach`; die Funktion bekommt zusätzlich eine kurze Überschrift je
  Grund. Keine zweite Einordnung.
- Die Versandseite zeigt ihre Liste „Nicht zustellbar“ mit demselben Baustein, nach Grund gruppiert.
- Dieselben Zahlen überall: Übersicht (Quote, Warnung), Versandliste (`zaehlung`), Bericht (auch für den
  Assistenten), Empfängerfilter „unzustellbar“ und Einzelansicht. „Zugestellt“ wird zu „übergeben“ bzw.
  „ohne Fehlermeldung“.
- Die Rückmeldungs-Mail geht wie heute einmal direkt nach dem Versand raus. Sie sagt dann „übergeben“ und dass
  Rückläufer auf der Seite „Zustellung“ erscheinen. Keine zweite Mail.

**Kein Öffnungs- oder Klick-Tracking.** Ausgewertet werden nur Fehlermeldungen der Mailserver.

## 3. Rückläufer lesen

**Abruf per POP3 über TLS**, je Mailserver ein- oder ausschaltbar (Seite „Mailserver“, Recht `mailserver.verwalten`):
Host, Port, Benutzer, Passwort (Vorschlag: wie beim Versand). Passwort verschlüsselt wie das SMTP-Passwort (auch
beim Schlüsselwechsel), Ziel geprüft wie beim Versand (`ziel_aufloesen`).

POP3 statt IMAP, weil Mailpit es anbietet (echter E2E-Test ohne eigenen Testserver) und das Protokoll klein genug
ist, um es ohne neues Paket zu sprechen. Grenze: Es sieht nur den Posteingang.

- **Nur lesen.** Nie löschen (`DELE` wird nicht gesendet). Schon gesehene Nachrichten merkt sich das Programm
  über ihre `UIDL`.
- Zuerst nur die Kopfzeilen (`TOP`). Ganz geladen (höchstens 1 MB) wird nur ein Zustellbericht
  (`multipart/report; report-type=delivery-status`, RFC 3464). Andere Post im selben Postfach wird weder
  gespeichert noch protokolliert.
- **Zuordnung:** Jede Sendung bekommt eine zufällige Kennung als `Message-ID` und zusätzlich als eigene Kopfzeile
  (falls der Postausgang die `Message-ID` ersetzt). Der Rückläufer enthält die Kopfzeilen der Ursprungsmail. Nur ein
  Treffer auf diese Kennung, und nur bei einem Versand desselben Kunden, ändert etwas. Gefälschte Rückläufer
  ohne Kennung bewirken damit nichts.
- Nur `Action: failed` zählt. „Verzögert“ und Abwesenheitsnotizen werden übergangen.
- Berichte ohne Kennung oder in freiem Text erscheinen als Zahl „nicht zuordenbar“, ohne Inhalt.
- Abruf alle 5 Minuten in einem eigenen Hintergrundlauf mit eigener Datenbank-Sperre, damit ein hängendes Postfach
  den Versand nicht bremst.

**Daten** (nur Hinzufügen, das vorige Abbild läuft weiter): `deliveries.kennung`, `ruecklauf_at`,
`ruecklauf_text` (Statuscode und Diagnose, höchstens 500 Zeichen); eine Tabelle der gesehenen `UIDL` je Mailserver;
die POP3-Felder an `mailserver`. Die Werte von `deliveries.status` bleiben, wie sie sind: „nicht angekommen“ ist
`failed` **oder** `ruecklauf_at` gesetzt.

Der Status der Person ändert sich nicht von selbst (kein automatisches „bereinigt“). Sie erscheint wie heute als
„unzustellbar“.

**Damit ändert sich eine frühere Festlegung:** `mandanten.md` und `mehrfach-newsletter.md` führen Rückläufer als
„nicht Teil“. Ohne sie beantwortet die Seite die Frage der Karte nicht.

**Nicht Teil:** IMAP, Webhooks von Versanddiensten, Spam-Beschwerden (Feedback-Schleifen), Auswertung der
Bestätigungs- und Willkommens-Mails, Rückläufer zu Versänden vor dem Einbau (ihnen fehlt die Kennung).

## 4. Zustellbarkeits-Check (B4361309) auf derselben Seite

Die Seite hat zwei Teile: **rückblickend** „Was ist angekommen“ (dieses Konzept) und **vorbeugend** „Kommt unsere
Post gut an?“ (B4361309: SPF, DKIM, DMARC der Absenderdomain, Spam-Bewertung). Dessen Inhalt legt sein eigenes
Konzept fest. Schon jetzt gilt: kein zweiter Menüpunkt und dieselben Wörter. Nützlich für dort: Mit dem Abruf aus
Abschnitt 3 ließe sich eine Test-Mail an die eigene Absenderadresse lesen und ihre Prüfergebnisse anzeigen (nur
aussagekräftig, wenn der Postausgang solche Mails prüft).

## 5. Größe und Baupakete

Schätzung; Zeilen einschließlich Tests.

| Paket | Inhalt | Größe | Aufwand (Agent) |
|---|---|---|---|
| **1. Seite und ehrliche Zahlen** | Seite „Zustellung“ aus den vorhandenen Daten, Gründe gruppiert, „übergeben“ statt „zugestellt“ überall, hell/dunkel, 390 px | **S–M**, ca. 500 Zeilen | 1 Auftrag, 2–3 h |
| **2. Rückläufer** | POP3-Einstellung, Abruf, Auswertung (neues Paket nur zum Zerlegen der Mail, z. B. `mail-parser`), Kennung je Sendung, Zahlen und „unzustellbar“ ergänzen, E2E mit Mailpit | **M–L**, ca. 1.200 Zeilen | 1 Auftrag, 5–7 h |
| **3. Zustellbarkeits-Check** | B4361309, eigenes Konzept | offen (grob M) | eigener Auftrag |

Reihenfolge 1 → 2 → 3, nacheinander: Alle berühren `versand.rs` oder `verwaltung.rs`.
Paket 1 allein beantwortet die Frage nur zum Teil; fertig ist die Karte erst mit Paket 2.

Zu Beginn von Paket 2 prüfen: Mailpits POP3 (`UIDL`, `TOP`) und ob der eingesetzte Postausgang Rückläufer an die
Absenderadresse schickt und die Ursprungs-Kopfzeilen mitgibt. Tests: nachgebaute Zustellberichte per SMTP in
Mailpit legen und abholen; dazu Fälle mit falscher Kennung, fremdem Kunden, „verzögert“ und kaputtem Aufbau.

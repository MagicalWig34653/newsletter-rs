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

- Jede Sendung zählt **genau einmal**: ohne Fehlermeldung, nicht angekommen (nach Grund), unklar, übersprungen,
  noch offen. **Unklar** sind „Versand unterbrochen“ und „unverständlich geantwortet“: Dort weiß niemand, ob die Mail
  rausging.
- Es gibt nie einen Beweis, dass eine Mail angekommen ist. Darum heißt es „ohne Fehlermeldung“, mit dem Satz
  „Rückläufer kommen meist in wenigen Minuten, manchmal erst nach Tagen.“
- „Ohne Fehlermeldung“ steht nur da, wenn alles drei gilt: Die Sendungen tragen eine Kennung, der Abruf läuft seit
  dem Versand ohne Fehler, und die **Probe** (Abschnitt 3) hat einmal einen Rückläufer gefunden. Sonst steht dort
  „196 an den Postausgang übergeben“ und darunter, was fehlt. „Eingerichtet“ allein genügt nicht, weil Rückläufer
  auch in einem anderen Postfach landen können.
- Die Gründe sind die vorhandenen aus `grund_einfach`; die Funktion bekommt zusätzlich eine kurze Überschrift je
  Grund. Keine zweite Einordnung. Dafür wird ihre Einordnung nach Statuscode und Diagnose herausgelöst: Heute
  erkennt sie nur Texte mit dem Vorsatz des Versandprogramms; ein nackter Rückläufer-Text („550 5.1.1 …“) ergäbe
  „Die Mail ließ sich nicht erstellen“. Beide Quellen nutzen dieselbe Zuordnung, mit Test je Beispiel.
- Die Liste „Nicht zustellbar“ zieht von der Versandseite hierher. Die Versandseite behält die Zahlen und verlinkt.
- Dieselben Zahlen überall: Übersicht (Quote, Warnung), Versandliste (`zaehlung`), Bericht (auch für den
  Assistenten), Empfängerfilter „unzustellbar“ und Einzelansicht. „Zugestellt“ wird zu „übergeben“ bzw.
  „ohne Fehlermeldung“.
- Die Rückmeldungs-Mail geht wie heute einmal direkt nach dem Versand raus. Sie sagt dann „übergeben“ und dass
  Rückläufer auf der Seite „Zustellung“ erscheinen. Keine zweite Mail.

**Kein Öffnungs- oder Klick-Tracking.** Ausgewertet werden nur Fehlermeldungen der Mailserver.

## 3. Rückläufer lesen

**Abruf per POP3**, je Mailserver ein- oder ausschaltbar (Seite „Mailserver“, Recht `mailserver.verwalten`):
Host, Port, TLS-Art, Benutzer, Passwort (Vorschlag: wie beim Versand). TLS-Arten wie beim Versand; „ohne
Verschlüsselung“ nur dort, wo sie auch für SMTP erlaubt ist (so läuft der E2E-Test gegen Mailpit).

- Passwort verschlüsselt wie das SMTP-Passwort, auch in `schluessel_wechseln`. Ändert sich das Ziel, wird es
  verworfen wie beim SMTP-Passwort: Ein übernommenes Passwort geht nie an einen neu eingetragenen Host.
- Ziel geprüft wie beim Versand (`ziel_aufloesen`), Verbindung an die geprüfte IP mit dem Namen im TLS. Zeitlimits
  und Höchstgrenzen für Zeilenlänge, Antwortgröße und Nachrichten je Lauf (auch beim ersten Lauf über ein volles
  Postfach).
- **Probe** (Knopf „Abruf prüfen“): meldet an, und schickt eine Mail an eine nicht existierende Adresse
  (`…@<zufall>.invalid`). Erst wenn ihr Rückläufer im Postfach ankommt, gilt der Abruf als gedeckt. Lehnt der
  Postausgang die Probe sofort ab, ist sie ohne Ergebnis, und es bleibt bei „übergeben“.
- Nicht Teil: Anbieter, die für POP eine OAuth-Anmeldung verlangen (z. B. Microsoft 365). App-Passwörter gehen.

POP3 statt IMAP, weil Mailpit es anbietet (echter E2E-Test ohne eigenen Testserver) und das Protokoll klein genug
ist, um es selbst zu sprechen (TLS mit `tokio-rustls`, das schon im Abhängigkeitsbaum liegt). Grenze: Es sieht nur
den Posteingang.

- **Nur lesen.** Nie löschen (`DELE` wird nicht gesendet). Schon gesehene Nachrichten merkt sich das Programm
  über ihre `UIDL`.
- Zuerst nur die Kopfzeilen (`TOP`). Geladen (bis 1 MB, Größeres gekürzt
  ausgewertet) wird nur ein Zustellbericht
  (`multipart/report; report-type=delivery-status`, RFC 3464). Andere Post im selben Postfach wird weder
  gespeichert noch protokolliert.
- **Zuordnung:** Jede Sendung bekommt eine zufällige Kennung als `Message-ID` und zusätzlich als eigene Kopfzeile
  (falls der Postausgang die `Message-ID` ersetzt). Der Rückläufer enthält die Kopfzeilen der Ursprungsmail. Nur ein
  Treffer auf diese Kennung, und nur bei einem Versand desselben Kunden, ändert etwas. Gefälschte Rückläufer
  ohne Kennung bewirken damit nichts. Die Kennung wird **vor** dem Senden gespeichert (im selben Schritt wie
  `sending`) und bleibt bei Wiederholungen gleich. `Message-ID` ist in `mailer::build` gesperrt, sie braucht ein
  eigenes Feld in `Mail`.
- Nur `Action: failed` zählt. „Verzögert“ und Abwesenheitsnotizen werden übergangen.
- Berichte ohne Kennung (die Ursprungs-Kopfzeilen sind nach RFC 3464 freiwillig) oder in freiem Text erscheinen als
  Zahl „nicht zuordenbar“, ohne Inhalt. Weil diese Zahl je Postfach entsteht (auch für Test-, Bestätigungs- und
  Willkommens-Mails oder ein Postfach mehrerer Kunden) und sich nicht nach Newslettern filtern lässt, steht sie nur
  auf der Seite „Mailserver“.
- Abruf alle 5 Minuten in einem eigenen Hintergrundlauf mit eigener Datenbank-Sperre, damit ein hängendes Postfach
  den Versand nicht bremst.

**Daten** (nur Hinzufügen, das vorige Abbild läuft weiter): `deliveries.kennung`, `ruecklauf_at`,
`ruecklauf_text` (Statuscode und Diagnose, höchstens 500 Zeichen); eine Tabelle der gesehenen `UIDL` je Mailserver;
die POP3-Felder an `mailserver`. Neue Spalten dürfen leer sein (`NULL`), die `UIDL`-Tabelle
löscht mit dem Mailserver (`ON DELETE CASCADE`), sonst könnte das vorige Abbild keinen Mailserver mehr löschen. Die Werte von `deliveries.status` bleiben, wie sie sind: „nicht angekommen“ ist
`failed` (außer „unklar“) **oder** `ruecklauf_at` gesetzt. Anzupassen sind `zaehlung`, `report`, `UNZUSTELLBAR`,
Zustell- und Abmeldequote, Verlauf der Person, die MCP-Texte, README und `verwaltung.md` samt PDF. Die
Mengengrenzen bleiben richtig, weil `status` unverändert bleibt.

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
| **1. Seite und ehrliche Zahlen** | Seite „Zustellung“ aus den vorhandenen Daten, Gründe gruppiert, „übergeben“ statt „zugestellt“ überall, hell/dunkel, 390 px | **M**, ca. 600 Zeilen | 1 Auftrag, 3–4 h |
| **2a. Abruf** | POP3-Einstellung, Abruf, Probe, Migration, Rechte, E2E mit Mailpit | **M–L**, ca. 1.000 Zeilen | 1 Auftrag, 4–5 h |
| **2b. Zuordnung** | Zustellberichte zerlegen (neues Paket, z. B. `mail-parser`), Kennung je Sendung, Zahlen und „unzustellbar“ ergänzen, E2E | **M–L**, ca. 1.000 Zeilen | 1 Auftrag, 4–5 h |
| **3. Zustellbarkeits-Check** | B4361309, eigenes Konzept | offen (grob M) | eigener Auftrag |

Reihenfolge 1 → 2a → 2b → 3, nacheinander: Alle berühren `versand.rs` oder `verwaltung.rs`.
Paket 1 allein beantwortet die Frage nur zum Teil; fertig ist die Karte erst mit Paket 2b.

**Vor** Paket 2a klären (Brain mit Betrieb): Mailpits POP3 (`UIDL`, `TOP`) und ob der eingesetzte Postausgang Rückläufer an die
Absenderadresse schickt, POP3 ohne OAuth anbietet und die
Ursprungs-Kopfzeilen mitgibt. Die Probe an `.invalid` am echten Postausgang bestätigen. Tests: nachgebaute Zustellberichte per SMTP in
Mailpit legen und abholen; dazu Fälle mit falscher Kennung, fremdem Kunden, „verzögert“ und kaputtem Aufbau.

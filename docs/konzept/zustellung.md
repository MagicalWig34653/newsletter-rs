# Zustellung: was angekommen ist und warum der Rest nicht

Stand 20.12.2026 (nach der Abnahme), Karte FBE7AD78. Gemeinsame Seite mit dem Zustellbarkeits-Check (Karte B4361309).
Beispielwerte unter `example.test`.
**Stand 23.12.2026 (Karte A4F0A6C5):** Aus Abschnitt 3 ist das Lesen per IMAP gebaut; die Rückläufer stehen im
Bericht des Versands unter „Nicht zustellbar“. Nicht gebaut: POP3, die Probe-Rückläufer, die Zahl „nicht zuordenbar“
und die Seite „Zustellung“.

## 1. Was das Programm heute weiß

- Je Empfänger und Versand gibt es eine Zeile in `deliveries`: `pending`, `sending`, `sent`, `failed`, `skipped`,
  dazu der Fehlertext `last_error`.
- **`sent` heißt nur: der eigene Postausgang hat die Mail angenommen.** Ob das Postfach beim Empfänger sie nimmt,
  entscheidet sich danach.
- Lehnt der Postausgang sofort ab (5xx) oder ist er nach allen Versuchen nicht erreichbar, steht `failed`.
  `versand::grund_einfach` übersetzt den Text schon in einen Satz in Alltagssprache; Versandseite, Rückmeldungs-Mail,
  Einzelansicht und Assistent nutzen ihn.
- Viele Absagen („Postfach gibt es nicht“, „voll“, „als Spam abgelehnt“) kommen vermutlich erst **später als eigene Mail**
  (Rückläufer; Annahme, der Anteil hängt vom Postausgang ab und wird vor Paket 2a geklärt) ins Postfach der Absenderadresse. Die liest heute niemand. Trotzdem sagt die Oberfläche
  „zugestellt“ und „Zustellquote“.

Die Frage der Karte lässt sich also nur beantworten, wenn das Programm die Rückläufer liest.

## 2. Die Seite „Zustellung“

Neuer Eintrag unter „Newsletter“ nach „Versände“, Recht `versand.lesen`, gefiltert nach den Newslettern der Person.

*Hier prüfen:* Zahl, Gründe und je Grund ein „Was tun?“. Das Kästchen oben ist nur der Platz für den
Zustellbarkeits-Check. Beispielwerte; die Bilder sind Entwürfe.

![Seite „Zustellung“ nach einem Versand, Rechner](../bilder/zustellung-konzept/01-zustellung-desktop.png)

![Seite „Zustellung“ nach einem Versand, Handy](../bilder/zustellung-konzept/01-zustellung-phone.png)

*Hier prüfen:* die anderen Zustände: noch kein Versand, Abruf nicht eingerichtet, Probe läuft, Abruf gestört.
Schon bekannte Ablehnungen bleiben in jedem dieser Zustände mit „Warum nicht?“ sichtbar.

![Zustände der Seite „Zustellung“, Rechner](../bilder/zustellung-konzept/02-zustaende-desktop.png)

![Zustände der Seite „Zustellung“, Handy](../bilder/zustellung-konzept/02-zustaende-phone.png)

Während die Seite lädt, stehen Platzhalter wie überall in der Verwaltung. Ohne das Recht `versand.lesen` fehlt der
Menüpunkt; ohne `mailserver.verwalten` steht statt des Knopfs „Bitte die Betreuung informieren“.

### Gründe und was zu tun ist

Unter jedem Grund stehen ein Satz „Was tun?“ und die Adressen. Ein Grund ohne Treffer erscheint nicht.

| Grund auf der Seite | Wann | Was tun? |
|---|---|---|
| Postfach gibt es nicht | Status `5.1.1`, „user unknown“, „no such user“ u. ä. | Die Person meldet sich mit der richtigen Adresse auf der Website neu an. Von Hand ändern lässt sich die Adresse nicht. |
| Adresse falsch geschrieben | schon vor dem Senden erkannt | wie „Postfach gibt es nicht“ |
| Domain unbekannt | `5.1.2`, `5.4.4`, „domain not found“ | wie „Postfach gibt es nicht“ |
| Postfach ist voll | `5.2.2`, „mailbox full“ | Nichts. Der nächste Newsletter versucht es wieder. |
| Als Spam abgelehnt | **nur** wenn die Antwort des Mailservers Spam ausdrücklich nennt | Die technische Betreuung informieren; die Domain-Prüfung oben ansehen. |
| Nur vorübergehend abgelehnt | mehrmals 4xx | Nichts. Der nächste Newsletter versucht es wieder. |
| Abgelehnt, Grund nicht erkannt | jede andere endgültige Ablehnung | Bei einzelnen Adressen nichts. Bei vielen die technische Betreuung informieren. |
| Fehler auf unserer Seite | Postausgang nicht erreichbar oder Mail nicht erstellbar | Die technische Betreuung informieren; an den Adressen liegt es nicht. |
| Unklar | „Versand unterbrochen“, unverständliche Antwort | Nicht noch einmal schicken. Ist die Mail wichtig, bei der Person nachfragen. |

**Reihenfolge:** Spam ausdrücklich genannt wird zuerst geprüft. „Mailbox unavailable“ und „recipient address
rejected“ (heute „Postfach gibt es nicht“) zählen nur noch so, wenn der Status `5.1.x` dazusteht; sonst „Grund nicht
erkannt“. Meldet ein Rückläufer `failed` mit Status `4.x.x` (z. B. Zustellfrist abgelaufen), ist das „Nur
vorübergehend abgelehnt“. Je Fall ein Test.

**Kein Grund wird geraten.** Der heutige Sammelsatz in `grund_einfach` („zum Beispiel als unerwünscht eingestuft“)
verliert den Klammerzusatz und wird zu „Abgelehnt, Grund nicht erkannt“. „Spam“ steht nur da, wo der Mailserver es
sagt (Test: eine nicht erkannte Ablehnung darf nie in der Spam-Gruppe landen).

- Jede Sendung zählt **genau einmal**: ohne Fehlermeldung, nicht angekommen (nach Grund), unklar, übersprungen,
  noch offen. **Unklar** sind „Versand unterbrochen“ und „unverständlich geantwortet“: Dort weiß niemand, ob die Mail
  rausging.
- Es gibt nie einen Beweis, dass eine Mail angekommen ist. Darum heißt es „ohne Fehlermeldung“, mit dem Satz
  „Rückläufer kommen meist in wenigen Minuten, manchmal erst nach Tagen.“
- „Ohne Fehlermeldung“ steht nur da, wenn alles drei gilt: Die Sendungen tragen eine Kennung, der Abruf läuft seit
  dem Versand ohne Fehler, und die **Probe** (Abschnitt 3) oder ein echter Versand hat einmal einen Rückläufer in diesem Postfach gefunden. Sonst steht dort
  „196 an den Postausgang übergeben“ und darunter, was fehlt. „Eingerichtet“ allein genügt nicht, weil Rückläufer
  auch in einem anderen Postfach landen können.
- Die Einordnung bleibt in `grund_einfach`; die Funktion liefert zusätzlich Überschrift und „Was tun?“ je Grund
  und bekommt die eine neue Unterscheidung „Spam ausdrücklich genannt“. Keine zweite Einordnung. Dafür wird ihre Einordnung nach Statuscode und Diagnose herausgelöst: Heute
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

**Abruf zuerst per IMAP, POP3 nur als Rückfall** (Lino 3.12. zum Versand-Postfach: „bevorzugt IMAP, POP3 als
Rückfall“). Je Mailserver ein- oder ausschaltbar (Seite „Mailserver“, Recht `mailserver.verwalten`): Art des Abrufs
(„IMAP“ vorgewählt, „POP3, falls Ihr Anbieter kein IMAP hat“), Host, Port, TLS-Art, Benutzer, Passwort (Vorschlag:
wie beim Versand). TLS-Arten wie beim Versand; „ohne Verschlüsselung“ nur dort, wo sie auch für SMTP erlaubt ist.
Das Programm wechselt nie von selbst den Weg.

- **IMAP** liest den Posteingang und den Spam-Ordner (dort landen Rückläufer gern; gefunden über die IMAP-Kennzeichnung
  `\Junk` nach RFC 6154, sonst über übliche Namen; wird keiner gefunden, sagt „Verbindung testen“ das), mit fertiger Bibliothek
  (z. B. `async-imap`) und TLS über `tokio-rustls`, das schon im Abhängigkeitsbaum liegt.
- **POP3** sieht nur den Posteingang. Das steht bei der Auswahl dabei.

*Hier prüfen:* Die Einrichtung auf „Mailserver“, IMAP vorgewählt.

![Rückläufer abholen auf „Mailserver“, Rechner](../bilder/zustellung-konzept/03-abruf-desktop.png)

![Rückläufer abholen auf „Mailserver“, Handy](../bilder/zustellung-konzept/03-abruf-phone.png)

- *Gebaut:* Beim Speichern prüft das Programm die Anmeldung am Postfach; einen zweiten Prüfknopf gibt es nicht.
- Passwort verschlüsselt wie das SMTP-Passwort, auch in `schluessel_wechseln`. Ändert sich das Ziel, wird es
  verworfen wie beim SMTP-Passwort: Ein übernommenes Passwort geht nie an einen neu eingetragenen Host.
- Ziel geprüft wie beim Versand (`ziel_aufloesen`), Verbindung an die geprüfte IP mit dem Namen im TLS. Zeitlimits
  und Höchstgrenzen für Zeilenlänge, Antwortgröße und Nachrichten je Lauf (auch beim ersten Lauf über ein volles
  Postfach).
- **Anmeldung am Postfach** prüft der vorhandene Knopf „Verbindung testen“ (`verbindungstest.md`) als weiteren
  Schritt, ohne Mail. Kein zweiter Prüfknopf dafür.
- **Probe** (Knopf „Probe-Rückläufer senden“): schickt eine Mail an eine nicht existierende Adresse
  (`…@<zufall>.invalid`). Erst wenn ihr Rückläufer im Postfach ankommt, gilt der Abruf als gedeckt. Viele
  Postausgänge lehnen `.invalid` sofort ab; dann geht eine zweite Probe an eine zufällige Adresse der eigenen
  Absender-Domain. Bringt auch sie keinen Rückläufer (z. B. weil die Domain alles annimmt), bleibt es bei „übergeben“,
  bis der erste echte Rückläufer zugeordnet ist; der zählt genauso als Nachweis.
- **Stand der Probe**, auf „Mailserver“ und unter der Zahl auf „Zustellung“: „Abruf wird geprüft, das kann einige
  Minuten dauern.“ Nach 30 Minuten ohne Rückläufer: „Die Probe kam nicht zurück. Landen Rückläufer in diesem
  Postfach? Bitte Postfach und Absenderadresse prüfen.“
- **Gemeinsamer Mailserver:** Rückläufer gehen an die Absenderadresse, und die kann je Kunde eine andere sein. Die
  Probe läuft darum je Absenderadresse; wessen Rückläufer nicht im abgerufenen Postfach ankommt, sieht „übergeben“.
- Nicht Teil: Anbieter, die eine OAuth-Anmeldung verlangen (z. B. Microsoft 365). App-Passwörter gehen.

- **Nur lesen.** Nie löschen, nie verschieben, nie als gelesen markieren (IMAP: `EXAMINE` und `BODY.PEEK`, POP3:
  kein `DELE`). Schon Gesehenes merkt sich das Programm (IMAP: je Ordner `UIDVALIDITY` und letzte `UID`; POP3:
  `UIDL`).
- Zuerst nur die Kopfzeilen (IMAP: `BODY.PEEK[HEADER]`, POP3: `TOP`). Geladen (bis 1 MB, Größeres gekürzt
  ausgewertet) wird nur ein Zustellbericht
  (`multipart/report; report-type=delivery-status`, RFC 3464). Andere Post im selben Postfach wird weder
  gespeichert noch protokolliert.
- **Zuordnung:** Jede Sendung bekommt eine zufällige Kennung als `Message-ID` und zusätzlich als eigene Kopfzeile
  (falls der Postausgang die `Message-ID` ersetzt). Der Rückläufer enthält die Kopfzeilen der Ursprungsmail. Nur ein
  Treffer auf diese Kennung, und nur bei einem Versand, der über diesen Mailserver lief, ändert etwas. Gefälschte Rückläufer
  ohne Kennung bewirken damit nichts. Die Kennung wird **vor** dem Senden gespeichert (im selben Schritt wie
  `sending`) und bleibt bei Wiederholungen gleich. `Message-ID` ist in `mailer::build` gesperrt, sie braucht ein
  eigenes Feld in `Mail`.
- Nur `Action: failed` zählt. „Verzögert“ und Abwesenheitsnotizen werden übergangen.
- Berichte ohne Kennung (die Ursprungs-Kopfzeilen sind nach RFC 6522 freiwillig) oder in freiem Text erscheinen als
  Zahl „nicht zuordenbar“, ohne Inhalt. Weil diese Zahl je Postfach entsteht (auch für Test-, Bestätigungs- und
  Willkommens-Mails oder ein Postfach mehrerer Kunden) und sich nicht nach Newslettern filtern lässt, steht sie nur
  auf der Seite „Mailserver“.
- Abruf alle 5 Minuten in einem eigenen Hintergrundlauf mit eigener Datenbank-Sperre, damit ein hängendes Postfach
  den Versand nicht bremst.

**Daten** (nur Hinzufügen, das vorige Abbild läuft weiter): `deliveries.tracking_id`, `bounced_at`,
`bounce_detail` (Statuscode und Diagnose, höchstens 500 Zeichen); eine Tabelle des schon Gesehenen je Mailserver;
die Abruf-Felder an `mailserver`. Neue Spalten dürfen leer sein (`NULL`), die neue Tabelle
löscht mit dem Mailserver (`ON DELETE CASCADE`), sonst könnte das vorige Abbild keinen Mailserver mehr löschen. Die Werte von `deliveries.status` bleiben, wie sie sind: „nicht angekommen“ ist
`failed` (außer „unklar“) **oder** `bounced_at` gesetzt. Anzupassen sind `zaehlung`, `report`, `UNZUSTELLBAR`,
Zustell- und Abmeldequote, Verlauf der Person, die MCP-Texte, README und `verwaltung.md` samt PDF. Die
Mengengrenzen bleiben richtig, weil `status` unverändert bleibt.

Der Status der Person ändert sich nicht von selbst (kein automatisches „bereinigt“). Sie erscheint wie heute als
„unzustellbar“.

**Damit ändert sich eine frühere Festlegung:** `mandanten.md` und `mehrfach-newsletter.md` führen Rückläufer als
„nicht Teil“. Ohne sie beantwortet die Seite die Frage der Karte nicht.

**Nicht Teil:** Webhooks von Versanddiensten, Spam-Beschwerden (Feedback-Schleifen), Auswertung der
Bestätigungs- und Willkommens-Mails, Rückläufer zu Versänden vor dem Einbau (ihnen fehlt die Kennung).

## 4. Zustellbarkeits-Check (B4361309) auf derselben Seite

Die Seite hat zwei Teile: **vorbeugend** „Kommt unsere Post gut an?“ (je Mailserver, oben) und **rückblickend** „Was
ist angekommen“ (dieses Konzept). Inhalt, Bilder und Größe des ersten Teils stehen in `zustellbarkeit.md`; dessen
Prüf-Mail nutzt den Abruf aus Abschnitt 3 und ergänzt dessen Regel „nur Zustellberichte laden“ um diese eine Mail.
Kein zweiter Menüpunkt, dieselben Wörter.

## 5. Größe und Baupakete

Schätzung; Zeilen einschließlich Tests.

| Paket | Inhalt | Größe | Aufwand (Agent) |
|---|---|---|---|
| **1. Seite und ehrliche Zahlen** | Seite „Zustellung“ aus den vorhandenen Daten, Gründe gruppiert, „übergeben“ statt „zugestellt“ überall, hell/dunkel, 390 px | **M**, ca. 600 Zeilen | 1 Auftrag, 3–4 h |
| **2a. Abruf (IMAP)** | Einstellung, IMAP-Abruf, Probe, Migration, Rechte, E2E mit Mailpit und IMAP-Attrappe | **M–L**, ca. 1.100 Zeilen | 1 Auftrag, 4–5 h |
| **2b. Zuordnung** | Zustellberichte zerlegen (neue Bibliothek für E-Mails), Kennung je Sendung, Zahlen und „unzustellbar“ ergänzen, E2E | **M–L**, ca. 1.000 Zeilen | 1 Auftrag, 4–5 h |
| **2c. POP3-Rückfall** | POP3 als zweite Wahl, E2E gegen Mailpit | **S**, ca. 300 Zeilen | 1 Auftrag, 1–2 h |
| **3. Zustellbarkeits-Check** | B4361309, siehe `zustellbarkeit.md`; die Spam-Einschätzung ist schon gebaut | zwei Pakete, je M | zwei Aufträge |

Reihenfolge 1 → 2a → 2b → 2c → 3, nacheinander: Alle berühren `versand.rs` oder `verwaltung.rs`.
Paket 1 zeigt „Abruf einrichten“ und den Hinweis auf die Domain-Prüfung noch nicht; beides kommt mit 2a bzw. 3.
Paket 1 allein beantwortet die Frage nur zum Teil; fertig ist die Karte erst mit Paket 2b.

**Vor** Paket 2a klären (Brain mit Betrieb): ob der eingesetzte Postausgang Rückläufer an die Absenderadresse
schickt, IMAP ohne OAuth anbietet und die Ursprungs-Kopfzeilen mitgibt. Die Probe an `.invalid` am echten
Postausgang bestätigen.

**Tests:** Mailpit kann kein IMAP. Weil Tests nur Attrappen oder Mailpit nutzen, bekommt IMAP eine kleine
Server-Attrappe in den E2E-Tests (Anmelden, Ordner, Lesen); POP3 wird echt gegen Mailpit getestet. Nachgebaute
Zustellberichte, dazu Fälle mit falscher Kennung, fremdem Kunden, „verzögert“ und kaputtem Aufbau. Die Attrappe
beweist nicht, dass ein echter Anbieter gleich antwortet; das zeigt erst die Probe am echten Postfach.

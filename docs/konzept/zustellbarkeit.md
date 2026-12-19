# Zustellbarkeit prüfen: je Mailserver und vor dem Versand

Stand 19.12.2026, Karte B4361309. Nur Konzept, noch kein Bau. Gemeinsame Seite „Zustellung“ mit der
Zustell-Analyse (Karte FBE7AD78, `zustellung.md`). Beispielwerte unter `example.test`; die Bilder sind Entwürfe.

## 1. Worum es geht

Zwei Fragen, vor dem Versand beantwortet:

1. **Darf man unserer Absender-Adresse trauen?** Je Mailserver: Ist die Domain so eingerichtet, dass große
   Postfach-Anbieter die Mail annehmen? Seit 2024 verlangen Google und Yahoo bei großen Mengen SPF, DKIM, DMARC und
   Abmelden mit einem Klick. Das Abmelden mit einem Klick schickt das Programm schon mit.
2. **Sieht dieser Newsletter nach Werbemüll aus?** Je Entwurf: eine Spam-Einschätzung vor der Freigabe.

Heute erklärt die Seite „Mailserver“ nur, was SPF, DKIM und DMARC sind, und bittet, in den Kopfzeilen einer
Test-Mail selbst nachzusehen.

## 2. Empfehlung in Kürze

- Domain-Prüfung auf der Seite **„Zustellung“**, eine Karte je Mailserver, in Alltagssprache mit „Was tun?“.
- Spam-Einschätzung **am Entwurf** im Kasten „Test und Freigabe“, aus **eigenen Regeln im Programm**: Ampel und
  konkrete Hinweise, keine Punktzahl. Sie warnt nur und sperrt nichts.
- **Kein fremder Prüfdienst.** Kein Inhalt verlässt den Server, ausgenommen die Mails, die ohnehin an den
  Postausgang gehen.

## 3. Domain-Prüfung je Mailserver

| Prüfung (so steht es da) | Technisch | Allein aus der Domain | Mit Prüf-Mail |
|---|---|---|---|
| Der Postausgang darf für die Domain senden | SPF | Eintrag da, genau einer, gültig | bestätigt, wenn das Postfach beim Empfang geprüft hat |
| Die Mails sind unterschrieben | DKIM | nicht prüfbar (der Name des Schlüssels steht nur in der Mail) | Unterschrift selbst nachgerechnet, passt sie zum Absender |
| Regel gegen gefälschte Absender | DMARC | Eintrag da, Stärke der Regel | zusätzlich: passen SPF oder DKIM zum Absender |
| Antworten an die Domain kommen an | MX | Eintrag da | – |

Zustände je Zeile: in Ordnung, Hinweis, fehlt, nicht prüfbar. Nie „alles in Ordnung“, solange ein Punkt nicht
prüfbar ist; dann steht „Teilweise geprüft“.

**Prüf-Mail.** „Jetzt prüfen“ fragt wie vor jeder Mail aus der Verwaltung zurück, fragt dann die Einträge der Domain ab und schickt eine kurze Mail an die **eigene Absenderadresse**. Bis Paket C gebaut ist, prüft der Knopf ohne Rückfrage nur die Einträge. Das Programm holt sie über den Abruf
aus der Zustell-Analyse (POP3) wieder ab und liest Unterschrift und Prüfvermerk. Es lädt nur diese eine Mail,
erkannt an ihrer Kennung. Grenze: Stellt ein Anbieter Post an sich selbst ohne Prüfung zu, fehlt der Vermerk zu
SPF. Dann steht dort, dass der Eintrag da ist, aber nicht am Empfang bestätigt wurde.

**Wann.** Von Hand über „Jetzt prüfen“; einmal täglich nur die Einträge (keine Mail). Wird der Mailserver
geändert, gilt das Ergebnis als „noch nicht geprüft“. Ein offener Punkt erscheint auch in der Übersicht unter
„Noch offen“, als Verweis auf diese Seite.

**Anleitung.** „Anleitung kopieren“ liefert einen kurzen Text für die Person, die die Domain verwaltet: welcher
Eintrag, unter welchem Namen. Einen fertigen Wert schlägt das Programm nur für DMARC vor (Einstiegsregel
`p=none`); den SPF- und DKIM-Wert kennt nur der Mail-Anbieter.

*Hier prüfen:* Versteht man ohne Erklärung, was offen ist und wer etwas tun muss?

![Seite „Zustellung“ mit einem offenen Punkt, Rechner](../bilder/zustellbarkeit-konzept/01-zustellung-offen-rechner.png)

![Seite „Zustellung“ mit einem offenen Punkt, Handy](../bilder/zustellbarkeit-konzept/01-zustellung-offen-handy.png)

*Hier prüfen:* Die Rückfrage vor der Prüf-Mail (Frage 3).

![Rückfrage vor der Prüf-Mail, Rechner](../bilder/zustellbarkeit-konzept/02-pruef-mail-rueckfrage-rechner.png)

![Rückfrage vor der Prüf-Mail, Handy](../bilder/zustellbarkeit-konzept/02-pruef-mail-rueckfrage-handy.png)

*Hier prüfen:* So sieht es nach der Prüfung aus, wenn alles stimmt.

![Alles in Ordnung, Rechner](../bilder/zustellbarkeit-konzept/03-zustellung-ok-rechner.png)

![Alles in Ordnung, Handy](../bilder/zustellbarkeit-konzept/03-zustellung-ok-handy.png)

*Hier prüfen:* Noch nie geprüft, läuft, teilweise, Fehler, ohne Recht, kein Mailserver.

![Weitere Zustände, Rechner](../bilder/zustellbarkeit-konzept/04-zustellung-zustaende-rechner.png)

![Weitere Zustände, Handy](../bilder/zustellbarkeit-konzept/04-zustellung-zustaende-handy.png)

## 4. Spam-Einschätzung vor dem Versand

Ergebnis: **Unauffällig**, **n Hinweise** oder **Bitte ansehen**. Jeder Hinweis nennt die Stelle und was daran
stört. Sie wird beim Speichern neu berechnet und gilt für den gespeicherten Stand.

| Regel | Stufe |
|---|---|
| Linktext nennt eine andere Adresse als das Linkziel | ansehen |
| Link über Kurz-Link-Dienst oder auf eine nackte IP-Adresse | ansehen |
| Absender-Adresse bei einem Gratis-Anbieter (z. B. gmail.com, gmx.de) | ansehen |
| Domain-Prüfung des gewählten Mailservers hat offene Punkte (Verweis, keine zweite Prüfung) | Hinweis |
| Betreff in Großbuchstaben, mehrere „!“ oder „?“, sehr lang | Hinweis |
| Typische Werbewörter im Betreff (kurze deutsche Liste) | Hinweis |
| Fast nur Bilder, Bilder ohne Beschreibung | Hinweis |
| Links ohne Verschlüsselung (`http://`) | Hinweis |
| HTML über 102 KB (Gmail schneidet ab, der Abmeldelink kann verschwinden) | Hinweis |

Links werden nur gelesen, **nie aufgerufen oder nachgeschlagen**.

**Ehrliche Grenze:** Ob eine Mail im Spam-Ordner landet, entscheidet jeder Anbieter selbst, vor allem nach dem Ruf
der Absender-Adresse. Diese Regeln finden grobe Fehler, keine Zustellung wird damit zugesagt. So steht es auch im
Kasten.

### Warum kein fertiger Spamfilter (Variante zu Frage 1)

Ein eigener `rspamd`-Container könnte zusätzlich eine Punktzahl liefern. Dagegen spricht:

- In der Grundeinstellung fragt er fremde Dienste ab: Vergleichslisten von rspamd.com („fuzzy“, dabei gehen
  Prüfsummen von Inhalten hinaus) und Sperrlisten für Links per DNS. Beides müsste abgeschaltet und bei jedem
  Update kontrolliert werden.
- Ohne diese Listen und ohne Training sagt die Punktzahl wenig; viele Regeln bewerten den Weg der Mail, den es vor
  dem Versand noch nicht gibt (z. B. fehlt die Unterschrift noch).
- Die Erklärungen sind englisch und technisch; für die Oberfläche müssten sie übersetzt werden.
- Ein weiterer Dienst im Betrieb (Compose und Swarm).

SpamAssassin hätte dieselben Nachteile. Quellen: <https://docs.rspamd.com/modules/fuzzy_check/>,
<https://docs.rspamd.com/modules/rbl/>.

*Hier prüfen:* Hinweise ohne Punktzahl, Freigabe bleibt möglich (Fragen 1 und 2).

![Spam-Einschätzung mit Hinweisen, Rechner](../bilder/zustellbarkeit-konzept/05-entwurf-hinweise-rechner.png)

![Spam-Einschätzung mit Hinweisen, Handy](../bilder/zustellbarkeit-konzept/05-entwurf-hinweise-handy.png)

*Hier prüfen:* Der unauffällige Fall.

![Unauffällig, Rechner](../bilder/zustellbarkeit-konzept/06-entwurf-unauffaellig-rechner.png)

![Unauffällig, Handy](../bilder/zustellbarkeit-konzept/06-entwurf-unauffaellig-handy.png)

*Hier prüfen:* Wird geprüft, noch nicht gespeichert, fehlgeschlagen.

![Weitere Zustände am Entwurf, Rechner](../bilder/zustellbarkeit-konzept/07-entwurf-zustaende-rechner.png)

![Weitere Zustände am Entwurf, Handy](../bilder/zustellbarkeit-konzept/07-entwurf-zustaende-handy.png)

*Hier prüfen:* Die Variante zu Frage 1 mit Punktzahl (nicht empfohlen).

![Variante mit Punktzahl, Rechner](../bilder/zustellbarkeit-konzept/08-entwurf-variante-punkte-rechner.png)

![Variante mit Punktzahl, Handy](../bilder/zustellbarkeit-konzept/08-entwurf-variante-punkte-handy.png)

## 5. Zusammen mit der Zustell-Analyse

- **Ein Menüpunkt „Zustellung“** (Recht `versand.lesen`). Oben je Mailserver „vorbeugend“, darunter „Was ist
  angekommen“. Ist alles in Ordnung, ist eine Karte nur wenige Zeilen hoch.
- „Jetzt prüfen“ braucht `mailserver.verwalten`.
- Der Erklärkasten „Absender-Domain vorbereiten“ auf der Seite „Mailserver“ **zieht um**. Dort bleiben nur der
  Stand in einem Wort und der Verweis. So steht die Prüfung an genau einer Stelle.
- Der Abruf (POP3) wird nur einmal gebaut, von der Zustell-Analyse. Deren Regel „nur Zustellberichte laden“ wird um
  die eigene Prüf-Mail ergänzt.
- Die Test-Mail-Knöpfe bleiben, wie sie sind.

*Hier prüfen:* Auf „Mailserver“ bleibt nur der Stand und der Verweis.

![Seite „Mailserver“ mit Verweis, Rechner](../bilder/zustellbarkeit-konzept/09-mailserver-verweis-rechner.png)

![Seite „Mailserver“ mit Verweis, Handy](../bilder/zustellbarkeit-konzept/09-mailserver-verweis-handy.png)

## 6. Technik

- **Neu im Code (Englisch):** `src/deliverability.rs` (Domain-Prüfung, Prüf-Mail), `src/spam_check.rs` (Regeln als
  reine Funktion über Betreff, Text, HTML, Absender). DNS, DKIM und DMARC mit der Bibliothek `mail-auth`
  (Apache-2.0 oder MIT).
- **Daten:** eine Tabelle `mail_server_checks` (Mailserver, Zeitpunkt, Ergebnis, Kennung der Prüf-Mail), löscht mit
  dem Mailserver. Nur Hinzufügen, das vorige Abbild läuft weiter. Die Spam-Einschätzung wird nicht gespeichert.
- **Für Assistenten (MCP):** neue Werkzeuge `check_mail_server` und `check_draft`; `test_mail_senden` nennt die
  Hinweise mit. Eine Prüf-Mail löst der Assistent nur mit ausdrücklicher Bestätigung aus.
- **Was den Server verlässt:** DNS-Anfragen zur Absender-Domain an den Namensdienst des Servers, und die Prüf-Mail
  an das eigene Postfach. Keine Inhalte an fremde Dienste.
- **Tests:** je Regel ein Beispiel; E2E mit Mailpit und einem kleinen Test-Namensdienst (nur im Testbau
  einstellbar), darunter fehlende Einträge, doppelter SPF-Eintrag, falsche Unterschrift, Zeitüberschreitung,
  fremder Kunde, fehlendes Recht; Browser-Test hell und dunkel.

## 7. Größe und Reihenfolge

Schätzung; Zeilen einschließlich Tests.

| Paket | Inhalt | Größe | Aufwand (Agent) | Setzt voraus |
|---|---|---|---|---|
| **A. Domain-Prüfung** | Karten auf „Zustellung“, Kasten umziehen, tägliche Prüfung, „Noch offen“, MCP | **M**, ca. 800 Zeilen | 1 Auftrag, 3–4 h | Seite „Zustellung“ (Paket 1 aus FBE7AD78) |
| **B. Spam-Einschätzung** | Regeln, Kasten am Entwurf, MCP | **M**, ca. 600 Zeilen | 1 Auftrag, 3 h | nichts |
| **C. Prüf-Mail** | Senden, abholen, Unterschrift nachrechnen, E2E | **M**, ca. 600 Zeilen | 1 Auftrag, 3–4 h | A und Abruf (Paket 2a aus FBE7AD78) |
| nur bei Variante in Frage 1 | `rspamd` in Compose und Swarm, abgeschottet | **M**, ca. 500 Zeilen | 1 Auftrag, 4 h | B |

A bis C zusammen: **ca. 2.000 Zeilen**, drei Aufträge. Bis C steht bei der Unterschrift „noch nicht prüfbar“.

## 8. Fragen an Lino

1. **Spam-Einschätzung:** Reichen Ampel und Hinweise aus eigenen Regeln (Empfehlung), oder soll zusätzlich eine
   Punktzahl aus einem eigenen Spamfilter-Dienst dazu (Bild „Variante“)?
2. **Freigabe:** Nur warnen (Empfehlung), oder bei „Bitte ansehen“ vor der Freigabe noch einmal nachfragen?
3. **Prüf-Mail:** Darf „Jetzt prüfen“ nach Rückfrage eine Mail an die eigene Absenderadresse schicken
   (Empfehlung), oder nur die Einträge der Domain ansehen?
4. **Sperrlisten:** Soll geprüft werden, ob die Versand-Adresse des Postausgangs auf einer Sperrliste steht? Dafür
   ginge diese Adresse an den Listen-Betreiber. Empfehlung: nein.
5. **Reihenfolge:** Zuerst B, weil es nichts voraussetzt, dann A und C zusammen mit der Zustell-Analyse
   (Empfehlung)?

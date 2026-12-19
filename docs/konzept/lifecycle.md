# Konzept: Kunden und Personen von Anfang bis Ende

Karten 8466046A (Person einem anderen Kunden zuordnen), 2599BBF6 (Kunden löschen), A47DE3A2 (Nutzer ohne
Einladungsmail, Zugang zurücksetzen). Stand 19.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.**
Alle Bilder zeigen erfundene Beispieldaten.

## Kurz

- **Person:** eine Seite je Person. Dort Gruppen, Zugang zurücksetzen, Sperren und (wer alle Kunden verwaltet)
  Kunden geben, verschieben, entfernen.
- **Kunde löschen:** in zwei Schritten, erst **Stilllegen** (umkehrbar), dann **Endgültig löschen**.
- **Ohne Einladungsmail:** Haken beim Anlegen wegnehmen, dann zeigt die Seite den Link zum Weitergeben.

## Fragen (Bilder dazu weiter unten)

1. **Eine Seite je Person** mit Gruppen, Zurücksetzen, Sperren und Kunden, in der Liste nur noch „Öffnen“?
   (Bild „alles an einem Ort“.) Empfehlung: ja.
2. **Kunde löschen in zwei Schritten** (erst stilllegen, dann endgültig)? Empfehlung: ja.
3. Personen, die **nur** bei dem gelöschten Kunden sind: mitlöschen? Empfehlung: ja, mit Namen in der Rückfrage.
   Alternative: Löschen erst, wenn alle verschoben oder gesperrt sind.
4. Beim Löschen auch **Fotos aus schon verschickten Mails** entfernen? Empfehlung: ja, sie gehören dem Kunden.
5. **Endgültig löschen auch im Assistenten?** Empfehlung: ja, aber nur mit einem Code, der dir dabei per E-Mail
   kommt.
6. Ohne E-Mail: **Link zum Weitergeben** wie gezeigt? Empfehlung: ja.
7. Beim Zurücksetzen: **alter Zugang gilt, bis der neue Link benutzt wird**? Empfehlung: ja; wer sofort raus soll,
   wird gesperrt.

## Was es heute gibt

| Vorgang | Kunde | Person |
|---|---|---|
| Anlegen | ja | ja, immer mit E-Mail |
| Ändern | umbenennen | Gruppen |
| Zuordnen, verschieben | – | nur zusätzlich „verbinden“, nicht verschieben oder entfernen |
| Sperren, stilllegen | – | sperren und entsperren |
| Löschen | – | – (bleibt so, siehe „Nicht dabei“) |
| Zugang zurücksetzen | – | ja: „Neuen Einrichtungslink schicken“ (seit 0.5.0) und „Passwort vergessen?“ auf der Anmeldeseite |

Das Zurücksetzen ist also schon da, heißt aber nicht so. Siehst du den Knopf bei dir nicht: Er fehlt bei dir selbst
und bei gesperrten Personen, und der Server muss mindestens 0.5.0 sein.

## 1. Person einem anderen Kunden zuordnen (8466046A)

Dazu liegt ein fast fertiger, noch nicht übernommener Entwurf vor. Die folgenden Bilder sind echte Aufnahmen daraus.

- Nur wer alle Kunden verwaltet: Zugang geben, Gruppen je Kunde, verschieben, entfernen.
- Letzten Kunden entfernen heißt sperren, mit Rückfrage. „Entsperren“ stellt den alten Stand her.
- Wer neu bei einem Kunden dazukommt, bekommt eine Hinweis-Mail (mit Rückfrage davor, wie bei jeder Mail).
- Alles steht im Protokoll, dasselbe geht im Assistenten.

![Seite je Person im Entwurf, Rechner](../bilder/lifecycle-concept/12-draft-person-rechner.png)
![Seite je Person im Entwurf, Handy](../bilder/lifecycle-concept/12-draft-person-handy.png)
![Verschieben, Rechner](../bilder/lifecycle-concept/13-draft-move-rechner.png)
![Verschieben, Handy](../bilder/lifecycle-concept/13-draft-move-handy.png)
![Letzter Kunde, Rechner](../bilder/lifecycle-concept/14-draft-last-customer-rechner.png)
![Letzter Kunde, Handy](../bilder/lifecycle-concept/14-draft-last-customer-handy.png)
![Gesperrt, Rechner](../bilder/lifecycle-concept/15-draft-blocked-rechner.png)
![Gesperrt, Handy](../bilder/lifecycle-concept/15-draft-blocked-handy.png)

**Änderung gegenüber dem Entwurf (Empfehlung, Frage 1):** Im Entwurf gibt es Gruppen ändern zweimal (Fenster in
der Liste und Seite je Person). Besser: Die Liste hat nur noch „Öffnen“, alles zur Person steht auf ihrer Seite.
Wer nur einen Kunden verwaltet, sieht dieselbe Seite ohne den Abschnitt „Kunden“.

![Person, alles an einem Ort, Rechner](../bilder/lifecycle-concept/10-person-rechner.png)
![Person, alles an einem Ort, Handy](../bilder/lifecycle-concept/10-person-handy.png)

**Variante B (nicht empfohlen):** alle Knöpfe auf der Karte in der Liste. Ein Klick weniger, aber vier bis fünf Knöpfe
je Person, auf dem Handy untereinander, und „Kunden“ braucht trotzdem eine eigene Seite.

![Variante B Knöpfe auf der Karte, Rechner](../bilder/lifecycle-concept/v1-buttons-on-card-rechner.png)
![Variante B Knöpfe auf der Karte, Handy](../bilder/lifecycle-concept/v1-buttons-on-card-handy.png)

## 2. Kunden löschen (2599BBF6)

### Schritt 1: Stilllegen

![Kundenliste, Rechner](../bilder/lifecycle-concept/01-customers-rechner.png)
![Kundenliste, Handy](../bilder/lifecycle-concept/01-customers-handy.png)
![Rückfrage Stilllegen, Rechner](../bilder/lifecycle-concept/02-archive-confirm-rechner.png)
![Rückfrage Stilllegen, Handy](../bilder/lifecycle-concept/02-archive-confirm-handy.png)

- Keine Anmeldungen mehr (Anmeldeseite, Formulare, Website), keine Versände; laufende und geplante werden angehalten.
- Die Anmeldeseite sagt „Eine Anmeldung ist zurzeit nicht möglich.“ Abmelde-Links gehen weiter.
- Personen dieses Kunden können dort nichts ansehen oder ändern. Haben sie nur diesen Kunden, sehen sie nach der
  Anmeldung „Dieser Kunde ist stillgelegt.“ Der Assistent bietet den Kunden nicht mehr an.
- „Wieder einschalten“ stellt alles her; angehaltene Versände startet man selbst neu.

![Stillgelegt, Rechner](../bilder/lifecycle-concept/03-archived-rechner.png)
![Stillgelegt, Handy](../bilder/lifecycle-concept/03-archived-handy.png)

### Schritt 2: Endgültig löschen

![Rückfrage Löschen, Rechner](../bilder/lifecycle-concept/04-delete-confirm-rechner.png)
![Rückfrage Löschen, Handy](../bilder/lifecycle-concept/04-delete-confirm-handy.png)

- Nur bei stillgelegten Kunden, nur für alle, die alle Kunden verwalten, mit Namen eintippen. Vorher kann man die
  Empfängerliste herunterladen (den Weg gibt es schon).
- Gelöscht wird alles, was nur diesem Kunden gehört: Empfänger samt Einwilligungen, Entwürfe, Versände, Berichte,
  Fotos, Formulare, Tags, Mailserver, Gruppen, eigene Adresse, sein Protokoll. Alles in einem Zug: ganz oder gar nicht.
- **Folgen, die bleiben:** Die Einwilligungs-Nachweise sind weg. Fotos in schon verschickten Mails werden nicht
  mehr angezeigt. In Datensicherungen stehen die Daten, bis diese überschrieben sind.
- Personen mit weiteren Kunden verlieren nur diesen. Zugänge, die es nur hier gibt, werden mitgelöscht (Frage 3).
  Wer alle Kunden verwaltet, bleibt.
- Es bleibt eine Zeile im Protokoll des ersten Kunden: wer wann welchen Kunden gelöscht hat, mit Anzahlen.
- **Der erste Kunde lässt sich nicht löschen** (über ihn laufen die Mails zu den Zugängen). Umbenennen geht.

![Versand läuft noch, Rechner](../bilder/lifecycle-concept/05-delete-blocked-rechner.png)
![Versand läuft noch, Handy](../bilder/lifecycle-concept/05-delete-blocked-handy.png)
![Alter Abmelde-Link, Rechner](../bilder/lifecycle-concept/06-old-link-rechner.png)
![Alter Abmelde-Link, Handy](../bilder/lifecycle-concept/06-old-link-handy.png)

![Anmeldeseite stillgelegt, Rechner](../bilder/lifecycle-concept/06b-signup-paused-rechner.png)
![Anmeldeseite stillgelegt, Handy](../bilder/lifecycle-concept/06b-signup-paused-handy.png)

**Variante B (nicht empfohlen):** sofort löschen in einem Schritt. Kürzer, aber ein Fehlgriff kostet alle Empfänger.
Auch verworfen: nur stilllegen ohne Löschen (die Daten eines gegangenen Kunden blieben für immer liegen).

![Variante B sofort löschen, Rechner](../bilder/lifecycle-concept/v2-delete-at-once-rechner.png)
![Variante B sofort löschen, Handy](../bilder/lifecycle-concept/v2-delete-at-once-handy.png)

## 3. Ohne Einladungsmail, Zugang zurücksetzen (A47DE3A2)

![Anlegen mit E-Mail, Rechner](../bilder/lifecycle-concept/07-invite-rechner.png)
![Anlegen mit E-Mail, Handy](../bilder/lifecycle-concept/07-invite-handy.png)
![Anlegen ohne E-Mail, Rechner](../bilder/lifecycle-concept/08-invite-without-mail-rechner.png)
![Anlegen ohne E-Mail, Handy](../bilder/lifecycle-concept/08-invite-without-mail-handy.png)
![Link zum Weitergeben, Rechner](../bilder/lifecycle-concept/09-link-once-rechner.png)
![Link zum Weitergeben, Handy](../bilder/lifecycle-concept/09-link-once-handy.png)
![Noch nicht eingerichtet, Rechner](../bilder/lifecycle-concept/10b-person-pending-rechner.png)
![Noch nicht eingerichtet, Handy](../bilder/lifecycle-concept/10b-person-pending-handy.png)

- Der Knopf heißt dann „Benutzer anlegen“ (heute „Benutzer einladen“).
- Nebeneffekt: Ein neuer Kunde ohne Mailserver bekommt so seine ersten Personen. Heute geht das nicht.
- Den Link auf dem Bildschirm gibt es **nur, solange der Zugang noch nie eingerichtet wurde**. Sonst könnte jemand
  mit Verwaltungsrecht sich als eine andere Person anmelden.
- Ohne E-Mail ist ein Passkey am besten: Mit Passwort verlangt ein neues Gerät einen Code per E-Mail (oder eine
  Authenticator-App).
- **Zugang zurücksetzen** ist der heutige Knopf „Neuen Einrichtungslink schicken“ unter klarem Namen und an einer
  Stelle (Seite der Person). Kein zweiter Weg daneben; „Passwort vergessen?“ auf der Anmeldeseite bleibt.

![Zugang zurückgesetzt, Rechner](../bilder/lifecycle-concept/11-reset-sent-rechner.png)
![Zugang zurückgesetzt, Handy](../bilder/lifecycle-concept/11-reset-sent-handy.png)

**Variante B (nicht empfohlen):** ein Startpasswort, das die Verwaltung vergibt. Sie kennt dann ein fremdes
Passwort, es braucht einen Zwang zum Ändern, und ein neues Gerät verlangt trotzdem die Code-Mail.

![Variante B Startpasswort, Rechner](../bilder/lifecycle-concept/v3-start-password-rechner.png)
![Variante B Startpasswort, Handy](../bilder/lifecycle-concept/v3-start-password-handy.png)

## Im Assistenten

Heute kann der Assistent Kunden nur auflisten. Dazu kommen (nur für die, die alle Kunden verwalten): Kunde anlegen, umbenennen,
stilllegen, einschalten, löschen (Frage 5); Personen auflisten, Kunden zuordnen, anlegen, sperren, zurücksetzen.
Den Einrichtungslink gibt der Assistent nie aus, er bliebe sonst im Chatverlauf stehen.

## Fehler, Laden, Rechte

Wie auf den bestehenden Seiten: Platzhalter beim Laden, „Erneut versuchen“ bei Ladefehlern, „Nicht freigegeben“
ohne Recht, Meldung in Alltagssprache, wenn Speichern oder Senden scheitert.

## Größe und Reihenfolge

Schätzung für den Bau durch Agenten, je mit Tests (erst rot), E2E, Bildern und Gegenlesen:

| Teil | Größe | Zeit | Was drin ist |
|---|---|---|---|
| 8466046A Zuordnen | M | 3–5 h | Entwurf auf den heutigen Stand bringen (40 Änderungen neuer), Namen im Code auf Englisch, eine Seite je Person |
| A47DE3A2 Ohne Mail, Zurücksetzen | S | 2–3 h | Haken, Link-Anzeige, Umbenennen des Knopfs, Assistent |
| 2599BBF6 Kunden löschen | L | 8–12 h | neuer Zustand „stillgelegt“ an allen Ein- und Ausgängen, Löschen über rund 12 Tabellen, Rückweg-Prüfung, Assistent |

**Empfehlung:** alle drei bauen, in dieser Reihenfolge: erst 8466046A (liegt fast fertig da und bringt die Seite
je Person), dann A47DE3A2 auf dieselbe Seite, dann 2599BBF6.

Im Bau zu prüfen: nach dem Löschen bleibt von dem Kunden keine Zeile übrig und bei den anderen fehlt keine; wer
ohne Kunde wäre, wird beim nächsten Start **nicht** still dem ersten Kunden zugeordnet (das macht das Programm heute
mit Personen ohne Kunden); ein stillgelegter Kunde nimmt auf keinem Weg eine Anmeldung an.

## Nicht dabei

Einzelne Personen löschen (Sperren reicht vorerst), Rechte je Kunde (eigene Karte 7425E3BB), Empfänger von einem
Kunden zum anderen umziehen (die Einwilligung gilt nur für den ursprünglichen Kunden).

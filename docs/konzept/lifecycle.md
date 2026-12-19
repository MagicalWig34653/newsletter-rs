# Konzept: Kunden und Personen von Anfang bis Ende

Karten 8466046A (Person einem anderen Kunden zuordnen), 2599BBF6 (Kunden löschen), A47DE3A2 (Nutzer ohne
Einladungsmail, Zugang zurücksetzen). Stand 19.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.**
Alle Bilder zeigen erfundene Beispieldaten.

## Kurz

- **Person:** eine Seite je Person. Dort alle Kunden mit ihren Gruppen, Zugang zurücksetzen und Sperren. Wer alle
  Kunden verwaltet, fügt dort Kunden hinzu, verschiebt und entfernt sie.
- **Kunde löschen:** in zwei Schritten, erst **Stilllegen** (umkehrbar), dann **Endgültig löschen**. Davor lassen sich
  die Einwilligungs-Nachweise herunterladen.
- **Ohne Einladungsmail:** Haken beim Anlegen wegnehmen, dann zeigt die Seite den Link zum Weitergeben.

## Fragen (Bilder dazu weiter unten)

1. **Eine Seite je Person** mit Kunden und Gruppen, Zurücksetzen und Sperren, in der Liste nur noch „Öffnen“?
   Empfehlung: ja.
2. **Kunde löschen in zwei Schritten** (erst stilllegen, dann endgültig)? Empfehlung: ja.
3. Soll ein stillgelegter Kunde **nach einer Frist von selbst gelöscht** werden? Empfehlung: nein, er bleibt liegen,
   bis jemand ihn bewusst löscht. Alternative: automatisch nach 90 Tagen.
4. **Einwilligungs-Nachweise:** vor dem Löschen herunterladen, dem Kunden geben und im System nichts behalten?
   Empfehlung: ja. Alternative: Das System hebt die Nachweise gesperrt drei Jahre auf und löscht sie dann selbst
   (etwa 3–4 Stunden mehr Bau).
5. Personen, die **nur** bei dem gelöschten Kunden sind: mitlöschen? Empfehlung: ja, mit Namen in der Rückfrage.
   Alternative: Löschen erst, wenn alle verschoben sind.
6. Beim Löschen auch **Fotos aus schon verschickten Mails** entfernen? Empfehlung: ja, sie gehören dem Kunden.
7. **Endgültig löschen auch im Assistenten?** Empfehlung: ja, aber nur mit einem Code, der dir dabei per E-Mail
   kommt.
8. Ohne E-Mail: **Link zum Weitergeben** (Empfehlung) oder ein Startpasswort, das die Verwaltung vergibt?
9. Darf auch der **Assistent den Einrichtungslink ausgeben**? Empfehlung: nein, er bliebe im Chatverlauf stehen. Dann
   legt der Assistent ohne Mail an, den Link holst du dir in der Oberfläche (oder er schickt die Einladung später).
   Alternative: ja, dann geht wirklich alles im Assistenten; der Link gilt 48 Stunden und nur einmal.
10. **Zurücksetzen:** Soll mit dem neuen Link alles Alte wegfallen (Passwort und alle Passkeys)? Empfehlung: ja. Bis
    der Link benutzt wird, gilt der alte Zugang; wer sofort raus soll, wird gesperrt. Heute bleiben alte Passkeys
    bestehen, ein neues Passwort ersetzt nur das alte Passwort.
11. Siehst du in „Personen & Rechte“ bei einer **anderen** Person den Knopf „Neuen Einrichtungslink schicken“? Wenn
    nicht, läuft bei dir ein Stand vor 0.5.0 und es fehlt ein Update.

## Was es heute gibt

| Vorgang | Kunde | Person |
|---|---|---|
| Anlegen | ja | ja, immer mit E-Mail |
| Ändern | umbenennen | Gruppen |
| Zuordnen, verschieben | – | nur zusätzlich „verbinden“, nicht verschieben oder entfernen |
| Sperren, stilllegen | – | sperren und entsperren |
| Löschen | – | – (bleibt so, siehe „Nicht dabei“) |
| Zugang zurücksetzen | – | ja: „Neuen Einrichtungslink schicken“ und „Passwort vergessen?“ auf der Anmeldeseite |

**Kommt der Knopf bei dir an?** Er steckt seit Version 0.5.0 in jeder Fassung (neueste: 0.11.1). Welche auf deinem
Server läuft, kann ich von hier nicht sehen (Frage 11). Er fehlt bei deiner eigenen Person und bei gesperrten
Personen.

**Versteht man ihn als Zurücksetzen?** Nein: Der Name sagt, was technisch passiert, nicht wozu. Darum heißt er
künftig „Zugang zurücksetzen“.

**Kann der Link ein neues Passwort setzen?** Ja, wenn für die Person ein Passwort erlaubt ist. Nicht erlaubt ist es
bei Personen, die alle Kunden verwalten und keine zweite Stufe haben; sie können nur einen Passkey einrichten.

## 1. Person einem anderen Kunden zuordnen (8466046A)

Die Seite je Person zeigt jeden Kunden mit seinen Gruppen, darunter „Kunde hinzufügen“:

![Person mit zwei Kunden, Rechner](../bilder/lifecycle-concept/10-person-rechner.png)
![Person mit zwei Kunden, Handy](../bilder/lifecycle-concept/10-person-handy.png)

„Kunde hinzufügen“ fragt Kunde und Gruppen; danach steht der neue Kunde auf der Seite:

![Kunde hinzufügen, Rechner](../bilder/lifecycle-concept/10c-add-customer-rechner.png)
![Kunde hinzufügen, Handy](../bilder/lifecycle-concept/10c-add-customer-handy.png)
![Kunde hinzugefügt, Rechner](../bilder/lifecycle-concept/10d-customer-added-rechner.png)
![Kunde hinzugefügt, Handy](../bilder/lifecycle-concept/10d-customer-added-handy.png)

„Verschieben“ beendet den Zugang beim alten Kunden in einem Zug:

![Verschieben, Rechner](../bilder/lifecycle-concept/10e-move-rechner.png)
![Verschieben, Handy](../bilder/lifecycle-concept/10e-move-handy.png)

Den letzten Kunden entfernen heißt sperren. Danach steht dort „gesperrt“, und „Entsperren“ holt den alten Stand
zurück:

![Letzten Kunden entfernen, Rechner](../bilder/lifecycle-concept/10f-last-customer-rechner.png)
![Letzten Kunden entfernen, Handy](../bilder/lifecycle-concept/10f-last-customer-handy.png)
![Gesperrt, Rechner](../bilder/lifecycle-concept/10g-blocked-rechner.png)
![Gesperrt, Handy](../bilder/lifecycle-concept/10g-blocked-handy.png)

- Nur wer alle Kunden verwaltet, darf Kunden hinzufügen, verschieben und entfernen. Wer nur einen Kunden verwaltet,
  sieht dessen Gruppen. Hat die Person auch woanders Zugang, fehlen Zurücksetzen und Sperren:

![Ohne das Recht über alle Kunden, Rechner](../bilder/lifecycle-concept/10h-other-customers-rechner.png)
![Ohne das Recht über alle Kunden, Handy](../bilder/lifecycle-concept/10h-other-customers-handy.png)

- Wer neu bei einem Kunden dazukommt, bekommt eine Hinweis-Mail. Alles steht im Protokoll.
- Es liegt ein fast fertiger, noch nicht übernommener Entwurf vor. Beim Bau wird er an diese Bilder angepasst
  (im Entwurf lassen sich Gruppen noch an zwei Stellen ändern).

**Variante B (nicht empfohlen):** alle Knöpfe auf der Karte in der Liste. Ein Klick weniger, aber vier Knöpfe je
Person, auf dem Handy untereinander, und die Kunden brauchen trotzdem eine eigene Seite.

![Variante B Knöpfe auf der Karte, Rechner](../bilder/lifecycle-concept/v1-buttons-on-card-rechner.png)
![Variante B Knöpfe auf der Karte, Handy](../bilder/lifecycle-concept/v1-buttons-on-card-handy.png)

## 2. Kunden löschen (2599BBF6)

### Schritt 1: Stilllegen

![Kundenliste, Rechner](../bilder/lifecycle-concept/01-customers-rechner.png)
![Kundenliste, Handy](../bilder/lifecycle-concept/01-customers-handy.png)
![Rückfrage Stilllegen, Rechner](../bilder/lifecycle-concept/02-archive-confirm-rechner.png)
![Rückfrage Stilllegen, Handy](../bilder/lifecycle-concept/02-archive-confirm-handy.png)

- Keine Anmeldungen mehr (Anmeldeseite, Formulare, Website), keine Versände; laufende und geplante werden gestoppt.
- Die Anmeldeseite sagt „Eine Anmeldung ist zurzeit nicht möglich.“ Abmelde-Links gehen weiter.
- Personen dieses Kunden können dort nichts ansehen oder ändern. Haben sie nur diesen Kunden, sehen sie nach der
  Anmeldung „Dieser Kunde ist stillgelegt.“ Der Assistent bietet den Kunden nicht mehr an.
- Stilllegen ist das Archiv: Alle Daten bleiben, ohne Frist (Frage 3). „Wieder einschalten“ stellt alles her;
  gestoppte Versände startet man selbst neu.

![Stillgelegt, Rechner](../bilder/lifecycle-concept/03-archived-rechner.png)
![Stillgelegt, Handy](../bilder/lifecycle-concept/03-archived-handy.png)
![Anmeldeseite stillgelegt, Rechner](../bilder/lifecycle-concept/06b-signup-paused-rechner.png)
![Anmeldeseite stillgelegt, Handy](../bilder/lifecycle-concept/06b-signup-paused-handy.png)

### Schritt 2: Endgültig löschen

![Rückfrage Löschen, Rechner](../bilder/lifecycle-concept/04-delete-confirm-rechner.png)
![Rückfrage Löschen, Handy](../bilder/lifecycle-concept/04-delete-confirm-handy.png)

Nur bei stillgelegten Kunden, nur für alle, die alle Kunden verwalten, mit Namen eintippen. Alles in einem Zug: ganz
oder gar nicht.

| Daten | Was passiert |
|---|---|
| Empfänger und Einwilligungs-Nachweise (auch Vormerkungen bei Tags) | gelöscht; vorher herunterladbar (Frage 4) |
| Kampagnen: Entwürfe, Versände, Berichte, Fotos | gelöscht (Fotos: Frage 6) |
| Vorlagen | eigene gibt es nicht; die Texte der Bestätigungs-Mails werden mitgelöscht |
| Tags, Formulare, Gruppen, eigene Adresse | gelöscht |
| Mailserver samt Zugangsdaten | gelöscht |
| Website-Schlüssel und Bot-Schutz-Schlüssel | gelöscht; die Website des Kunden kann danach niemanden mehr anmelden, das Formular dort sollte weg |
| Mitglieder (Personen) | wer weitere Kunden hat, verliert nur diesen; wer nur hier ist, wird mitgelöscht (Frage 5); wer alle Kunden verwaltet, bleibt |
| Protokoll des Kunden | gelöscht; im Protokoll des ersten Kunden bleibt eine Zeile: wer wann welchen Kunden gelöscht hat, mit Anzahlen |

In Datensicherungen stehen die Daten, bis diese überschrieben sind.

**Wie lange müssen die Nachweise aufbewahrt werden?** Die DSGVO nennt keine feste Frist. Man muss eine Einwilligung
belegen können, solange man sich auf sie beruft, und auch danach noch, falls jemand Ansprüche stellt; die übliche
Verjährung dafür sind drei Jahre (§ 195 BGB). Verantwortlich ist der Kunde; wer für ihn verschickt, gibt die Daten am
Ende zurück oder löscht sie. Das ist meine Einschätzung, keine Rechtsberatung. **Wichtig:** Die heutige
Empfängerliste zum Herunterladen reicht als Nachweis nicht, ihr fehlen IP-Adressen und die Fassung des
Einwilligungstextes. Gebaut wird darum ein eigener Download mit allem.

**Der erste Kunde lässt sich nicht löschen** (über ihn laufen die Anmelde- und Einladungsmails), also bleibt immer
mindestens ein Kunde. Umbenennen geht.

Sind beim Löschen noch Mails auf dem Weg, wartet das System:

![Noch nicht löschbar, Rechner](../bilder/lifecycle-concept/05-delete-blocked-rechner.png)
![Noch nicht löschbar, Handy](../bilder/lifecycle-concept/05-delete-blocked-handy.png)
![Gelöscht, Rechner](../bilder/lifecycle-concept/05b-deleted-rechner.png)
![Gelöscht, Handy](../bilder/lifecycle-concept/05b-deleted-handy.png)
![Nur der erste Kunde, Rechner](../bilder/lifecycle-concept/05c-only-first-rechner.png)
![Nur der erste Kunde, Handy](../bilder/lifecycle-concept/05c-only-first-handy.png)

Ein alter Abmelde-Link führt danach auf eine neutrale Seite ohne Kundennamen:

![Alter Abmelde-Link, Rechner](../bilder/lifecycle-concept/06-old-link-rechner.png)
![Alter Abmelde-Link, Handy](../bilder/lifecycle-concept/06-old-link-handy.png)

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

- Überall heißt es **Person**: Der Knopf wird „Person anlegen“ (heute „Benutzer einladen“).
- Die Mail lässt sich später nachholen („Einladung per E-Mail schicken“).
- Nebeneffekt: Ein neuer Kunde ohne Mailserver bekommt so seine ersten Personen. Heute geht das nicht.
- Den Link auf dem Bildschirm gibt es **nur, solange der Zugang noch nie eingerichtet wurde**. Sonst könnte jemand
  mit Verwaltungsrecht sich als eine andere Person anmelden.
- Ohne E-Mail ist ein Passkey am besten: Mit Passwort verlangt ein neues Gerät einen Code per E-Mail (oder eine
  Authenticator-App).
- **Zugang zurücksetzen** ist der heutige Knopf unter klarem Namen und an einer Stelle (Seite der Person).
  „Passwort vergessen?“ auf der Anmeldeseite bleibt.

![Zugang zurückgesetzt, Rechner](../bilder/lifecycle-concept/11-reset-sent-rechner.png)
![Zugang zurückgesetzt, Handy](../bilder/lifecycle-concept/11-reset-sent-handy.png)
![Zurücksetzen ohne erlaubtes Passwort, Rechner](../bilder/lifecycle-concept/11b-reset-passkey-only-rechner.png)
![Zurücksetzen ohne erlaubtes Passwort, Handy](../bilder/lifecycle-concept/11b-reset-passkey-only-handy.png)
![E-Mail ging nicht raus, Rechner](../bilder/lifecycle-concept/11c-reset-failed-rechner.png)
![E-Mail ging nicht raus, Handy](../bilder/lifecycle-concept/11c-reset-failed-handy.png)

**Variante B (nicht empfohlen):** ein Startpasswort, das die Verwaltung vergibt. Sie kennt dann ein fremdes
Passwort, es braucht einen Zwang zum Ändern, und ein neues Gerät verlangt trotzdem die Code-Mail.

![Variante B Startpasswort, Rechner](../bilder/lifecycle-concept/v3-start-password-rechner.png)
![Variante B Startpasswort, Handy](../bilder/lifecycle-concept/v3-start-password-handy.png)

## Im Assistenten

Heute kann der Assistent Kunden nur auflisten. Dazu kommt alles, was die Oberfläche kann, mit denselben Rechten und
im Protokoll:

- **Kunden:** anlegen, umbenennen, stilllegen, wieder einschalten, Nachweise herunterladen, löschen (Frage 7).
- **Personen:** auflisten, anlegen mit oder ohne Mail, Einladung nachholen, Gruppen ändern, Kunde hinzufügen,
  verschieben, entfernen, sperren, entsperren, Zugang zurücksetzen.
- **Einzige offene Ausnahme:** den Einrichtungslink ausgeben (Frage 9).

## Laden, Fehler, Rechte

![Lädt, Rechner](../bilder/lifecycle-concept/16-loading-rechner.png)
![Lädt, Handy](../bilder/lifecycle-concept/16-loading-handy.png)
![Laden fehlgeschlagen, Rechner](../bilder/lifecycle-concept/17-load-error-rechner.png)
![Laden fehlgeschlagen, Handy](../bilder/lifecycle-concept/17-load-error-handy.png)
![Nicht freigegeben, Rechner](../bilder/lifecycle-concept/18-no-access-rechner.png)
![Nicht freigegeben, Handy](../bilder/lifecycle-concept/18-no-access-handy.png)

Scheitert Speichern oder Löschen, bleibt alles wie vorher, mit einer Meldung in Alltagssprache.

## Größe und Reihenfolge

Schätzung für den Bau durch Agenten, je mit Tests (erst rot), E2E, Bildern und Gegenlesen:

| Teil | Größe | Zeit | Was drin ist |
|---|---|---|---|
| 8466046A Zuordnen | M | 3–5 h | Entwurf auf den heutigen Stand bringen, Namen im Code auf Englisch, eine Seite je Person |
| A47DE3A2 Ohne Mail, Zurücksetzen | S | 2–4 h | Haken, Link-Anzeige, Umbenennen des Knopfs, Altes entfernen (Frage 10), Assistent |
| 2599BBF6 Kunden löschen | L | 9–13 h | Zustand „stillgelegt“ an allen Ein- und Ausgängen, Nachweis-Download, Löschen über rund 12 Tabellen, Rückweg-Prüfung, Assistent |

**Empfehlung:** alle drei bauen, in dieser Reihenfolge: erst 8466046A (liegt fast fertig da und bringt die Seite
je Person), dann A47DE3A2 auf dieselbe Seite, dann 2599BBF6.

Im Bau zu prüfen: nach dem Löschen bleibt von dem Kunden keine Zeile übrig und bei den anderen fehlt keine; wer
ohne Kunde wäre, wird beim nächsten Start **nicht** still dem ersten Kunden zugeordnet (das macht das Programm heute
mit Personen ohne Kunden); ein stillgelegter Kunde nimmt auf keinem Weg eine Anmeldung an.

## Nicht dabei

Einzelne Personen löschen (Sperren reicht vorerst), Rechte je Kunde (eigene Karte 7425E3BB), Empfänger von einem
Kunden zum anderen umziehen (die Einwilligung gilt nur für den ursprünglichen Kunden).

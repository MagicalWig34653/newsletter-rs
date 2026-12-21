# Konzept: Kunden löschen, Personen anlegen, Zugang zurücksetzen

Karten 2599BBF6 und A47DE3A2. Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Alle Bilder sind Skizzen
mit erfundenen Namen. Die ersten Seiten reichen zum Entscheiden, im Anhang stehen die übrigen Zustände.

## Kurz

- **Kunde löschen:** erst **Stilllegen** (umkehrbar), dann **Endgültig löschen** mit Namen eintippen.
- **Person ohne Einladungsmail anlegen:** Haken weg, dann bekommst du einen Link zum Weitergeben.
- **Zugang zurücksetzen:** ein klar benannter Knopf auf der Seite der Person, statt „Neuen Einrichtungslink schicken“.

## Deine Entscheidungen

Am schnellsten: „alles wie empfohlen“ oder die Nummern, bei denen du es anders willst.

<table><colgroup><col style="width:6%"><col style="width:32%"><col style="width:29%"><col style="width:33%"></colgroup>
<tr><th>Nr.</th><th>Frage</th><th>Empfehlung</th><th>Die Alternative</th></tr>
<tr><td>1</td><td>Kunden in zwei Schritten löschen: erst stilllegen, dann endgültig?</td><td><b>Ja.</b> Ein Fehlgriff lässt sich zurückholen.</td><td>Sofort löschen: ein Schritt weniger, aber ein Fehlgriff kostet alle Empfänger (Bild im Anhang).</td></tr>
<tr><td>2</td><td>Bleibt ein stillgelegter Kunde liegen, bis ihn jemand löscht?</td><td><b>Ja.</b> Nichts verschwindet von selbst.</td><td>Automatisch nach 90 Tagen löschen.</td></tr>
<tr><td>3</td><td>Einwilligungs-Nachweise vor dem Löschen herunterladen und danach nichts behalten?</td><td><b>Ja.</b> Die Nachweise gehören dem Kunden.</td><td>Das System hebt sie drei Jahre gesperrt auf. Mehr Aufwand, und du behältst Daten eines früheren Kunden.</td></tr>
<tr><td>4</td><td>Personen mitlöschen, die es nur bei diesem Kunden gibt?</td><td><b>Ja,</b> mit Namen in der Rückfrage.</td><td>Löschen erst, wenn diese Personen einem anderen Kunden zugewiesen sind.</td></tr>
<tr><td>5</td><td>Ohne E-Mail einen Link zum Weitergeben?</td><td><b>Ja.</b> Die Person wählt ihr Passwort selbst.</td><td>Startpasswort: Du kennst dann ein fremdes Passwort (Bild im Anhang).</td></tr>
<tr><td>6</td><td>Fällt beim Zurücksetzen alles Alte weg, sobald die Person den Link benutzt?</td><td><b>Ja,</b> Passwort und alle Passkeys.</td><td>Wie heute: alte Passkeys gelten weiter. Bei einem verlorenen Gerät ist das ein Risiko.</td></tr>
<tr><td>7</td><td>Darf auch der Assistent einen Kunden endgültig löschen?</td><td><b>Ja,</b> nur mit einem Code, den du per E-Mail bekommst.</td><td>Nur in der Oberfläche.</td></tr>
<tr><td>8</td><td>Zeigt der Assistent den Link zum Weitergeben?</td><td><b>Nein,</b> er bliebe im Chatverlauf stehen. Anlegen geht, den Link holst du in der Oberfläche.</td><td>Ja: alles bleibt im Chat. Wer den Verlauf liest, kann den Zugang einrichten, solange der Link gilt.</td></tr>
</table>

<div style="break-before:page"></div>

## Ablauf 1: Kunde löschen

Das darf nur, wer alle Kunden verwaltet. Der Weg: **Kunden → Stilllegen → Endgültig löschen**.

<table><colgroup><col style="width:70%"><col style="width:30%"></colgroup>
<tr><td><b>1. Stilllegen.</b> Die Rückfrage sagt, was ab sofort gilt. Laufende und geplante Versände stoppen.<br><br><img src="../bilder/customers-users-concept/steps/a1-archive-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/a1-archive-phone.png"></td></tr>
<tr><td><b>2. Stillgelegt.</b> Alle Daten sind noch da. „Wieder einschalten“ holt den Kunden zurück; gestoppte Versände startest du danach selbst neu.<br><br><img src="../bilder/customers-users-concept/steps/a2-archived-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/a2-archived-phone.png"></td></tr>
<tr><td><b>3. Endgültig löschen.</b> Mit Zahlen, Namen der betroffenen Personen und Download der Nachweise. Erst mit dem richtigen Namen geht der Knopf an.<br><br><img src="../bilder/customers-users-concept/steps/a3-delete-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/a3-delete-phone.png"></td></tr>
<tr><td><b>4. Gelöscht.</b> Ganz oder gar nicht: Scheitert etwas, bleibt alles wie vorher.<br><br><img src="../bilder/customers-users-concept/steps/a4-deleted-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/a4-deleted-phone.png"></td></tr>
</table>

<div style="break-before:page"></div>

### Was mit den Daten passiert

| Daten | Stillgelegt | Endgültig gelöscht |
|---|---|---|
| Empfänger und Einwilligungs-Nachweise | bleiben | weg, vorher herunterladbar (Frage 3) |
| Entwürfe, Versände, Berichte | bleiben, Versände gestoppt | weg |
| Fotos | bleiben | weg, auch in schon verschickten Mails |
| Vorlagen | – | Eigene Vorlagen gibt es nicht. Die Texte der Bestätigungs-Mail sind weg. |
| Tags, Formulare, Gruppen, eigene Adresse | bleiben, Formulare nehmen nichts an | weg |
| Mailserver, Website-Schlüssel | bleiben | weg. Das Formular auf der Website des Kunden sollte dann auch weg. |
| Personen | können dort nichts ansehen oder ändern | Wer weitere Kunden hat, verliert nur diesen. Wer nur hier ist: Frage 4. Wer alle Kunden verwaltet, bleibt. |
| Abmelde-Links in alten Mails | gehen weiter | führen auf eine Seite „Diese Adresse bekommt keine Mails mehr“ |
| Protokoll | bleibt, mit Eintrag | weg. Beim ersten Kunden bleibt eine Zeile: wer, wann, welcher Kunde, wie viele Empfänger. |

In Datensicherungen stehen die Daten, bis diese überschrieben sind. Der **erste Kunde** lässt sich nicht löschen, über ihn
laufen die Anmelde- und Einladungsmails. So bleibt immer mindestens ein Kunde.

### Wie lange müssen die Nachweise aufbewahrt werden?

Die DSGVO nennt keine feste Frist. Eine Einwilligung muss man belegen können, solange man sich auf sie beruft (Art. 7), und
danach noch, falls jemand Ansprüche stellt. Üblich sind dafür **drei Jahre zum Jahresende** (§§ 195, 199 BGB). Die fünf
Jahre aus § 7a UWG gelten nur für Telefonwerbung. In der Pflicht ist der Kunde, nicht du als Dienstleister. Darum die
Empfehlung: Er bekommt die Nachweise, du behältst nichts. Das ist meine Einschätzung, keine Rechtsberatung.

Die Empfängerliste, die man heute herunterladen kann, reicht dafür nicht: IP-Adressen und die Fassung des
Einwilligungstextes fehlen. Gebaut wird deshalb ein eigener Download mit beidem.

<div style="break-before:page"></div>

## Ablauf 2: Person anlegen, auch ohne E-Mail

Überall heißt es jetzt **Person**. Der Knopf „Benutzer einladen“ wird zu **„Person anlegen“**.

<table><colgroup><col style="width:70%"><col style="width:30%"></colgroup>
<tr><td><b>1. Anlegen.</b> „Per E-Mail schicken“ ist an wie heute. Ohne Haken heißt der Knopf „Anlegen ohne E-Mail“.<br><br><img src="../bilder/customers-users-concept/steps/b1-add-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/b1-add-phone.png"></td></tr>
<tr><td><b>2. Link weitergeben,</b> zum Beispiel per Messenger. Er gilt 48 Stunden und einmal.<br><br><img src="../bilder/customers-users-concept/steps/b2-link-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/b2-link-phone.png"></td></tr>
<tr><td><b>3. Später nachholen.</b> Solange der Zugang nicht eingerichtet ist, gibt es auf der Seite der Person beides: E-Mail oder Link.<br><br><img src="../bilder/customers-users-concept/steps/b3-pending-desktop.png"></td><td><img src="../bilder/customers-users-concept/steps/b3-pending-phone.png"></td></tr>
</table>

- Den Link zeigt die Oberfläche **nur, solange der Zugang noch nie eingerichtet war**. Sonst könnte sich jemand aus der
  Verwaltung als eine andere Person anmelden.
- Ein neuer Kunde ohne Mailserver bekommt so auch seine ersten Personen.
- Hat die Person schon einen Zugang bei einem anderen Kunden, braucht sie keinen Link. Das steht dann dort.

<div style="break-before:page"></div>

## Ablauf 3: Zugang zurücksetzen

<table><colgroup><col style="width:70%"><col style="width:30%"></colgroup>
<tr><td><b>1. Seite der Person.</b> Der Knopf steht bei „Anmeldung“ und sagt darunter, was passiert.<br><br><img src="../bilder/customers-users-concept/steps/c1-person-desktop.png" style="max-height:86mm"></td><td><img src="../bilder/customers-users-concept/steps/c1-person-phone.png" style="max-height:102mm"></td></tr>
<tr><td><b>2. Link ist unterwegs.</b> Bis die Person ihn benutzt, gilt der alte Zugang. Soll jemand sofort raus, ist „Zugang sperren“ richtig.<br><br><img src="../bilder/customers-users-concept/steps/c2-reset-sent-desktop.png" style="max-height:86mm"></td><td><img src="../bilder/customers-users-concept/steps/c2-reset-sent-phone.png" style="max-height:102mm"></td></tr>
</table>

- **Kommt der Knopf bei dir an?** Ja. Den Vorläufer gibt es seit Version 0.6.0. Dein Server bietet dem Assistenten
  Werkzeuge an, die erst ab 0.11.2 dabei sind, er ist also neuer. Bei dir selbst und bei gesperrten Personen fehlt der
  Knopf.
- **Geht damit ein neues Passwort?** Ja. Ausnahme: Wer alle Kunden verwaltet und keine zweite Stufe hat, kann nur einen
  Passkey einrichten. Der Text am Knopf sagt das dann auch so.
- „Passwort vergessen?“ auf der Anmeldeseite bleibt, wie es ist.

## Im Assistenten

Dieselben Rechte und derselbe Eintrag im Protokoll wie in der Oberfläche:

- **Kunden:** anlegen, umbenennen, stilllegen, wieder einschalten, Nachweise herunterladen, endgültig löschen (Frage 7).
- **Personen:** anlegen mit oder ohne E-Mail, Einladung nachholen, Zugang zurücksetzen. Den Link zeigt er nicht (Frage 8).

## Reihenfolge und Grenzen

1. Zuerst **A47DE3A2** (klein): Haken, Link, neuer Knopfname. Baut auf der Seite der Person auf, die gerade mit 8466046A
   entsteht.
2. Dann **2599BBF6** (groß): Stilllegen wirkt an jedem Eingang und Ausgang, dazu Download und Löschen.

Nicht dabei: Objekte einem anderen Kunden zuweisen (8466046A, läuft schon), Rollen je Kunde (7425E3BB; kommen sie,
steht in den Skizzen „Rolle“ statt „Gruppen“) und einzelne Personen löschen (Sperren reicht vorerst).

**Beim Bau zu prüfen:**

- Nach dem Löschen bleibt vom Kunden keine Zeile übrig, und bei den anderen fehlt keine.
- Was vorher einem anderen Kunden zugewiesen wurde, bleibt, samt alten Abmelde-Links.
- Ein stillgelegter Kunde nimmt auf keinem Weg eine Anmeldung an.
- Personen ohne Kunden landen nicht still beim ersten Kunden. Das macht das Programm heute beim Start.

<div style="break-before:page"></div>

## Anhang: weitere Zustände

### Kunden

<p><img alt="Löschen: Name stimmt noch nicht" src="../bilder/customers-users-concept/a5-delete-mismatch.png" style="max-height:108mm"></p>

<p><img alt="Löschen, während noch Mails auf dem Weg sind" src="../bilder/customers-users-concept/a6-delete-waiting.png" style="max-height:108mm"></p>

<p><img alt="Löschen hat nicht geklappt" src="../bilder/customers-users-concept/a7-delete-failed.png" style="max-height:108mm"></p>

<p><img alt="Nur der erste Kunde" src="../bilder/customers-users-concept/a8-only-first.png" style="max-height:108mm"></p>

<p><img alt="Anmeldeseite des stillgelegten Kunden" src="../bilder/customers-users-concept/a9-signup-paused.png" style="max-height:108mm"></p>

<p><img alt="Person des stillgelegten Kunden meldet sich an" src="../bilder/customers-users-concept/a10-member-paused.png" style="max-height:108mm"></p>

<p><img alt="Alter Abmelde-Link nach dem Löschen" src="../bilder/customers-users-concept/a11-old-link.png" style="max-height:108mm"></p>

<p><img alt="Kunden: lädt" src="../bilder/customers-users-concept/a12-loading.png" style="max-height:108mm"></p>

<p><img alt="Kunden: Laden fehlgeschlagen" src="../bilder/customers-users-concept/a13-load-error.png" style="max-height:108mm"></p>

<p><img alt="Kunden ohne das Recht" src="../bilder/customers-users-concept/a14-no-access.png" style="max-height:108mm"></p>

### Personen

<p><img alt="Person anlegen mit E-Mail" src="../bilder/customers-users-concept/b4-add-with-mail.png" style="max-height:108mm"></p>

<p><img alt="Person angelegt, E-Mail ist unterwegs" src="../bilder/customers-users-concept/b5-invited.png" style="max-height:108mm"></p>

<p><img alt="Person angelegt, E-Mail ging nicht raus" src="../bilder/customers-users-concept/b6-mail-failed.png" style="max-height:108mm"></p>

<p><img alt="Person hat schon einen Zugang" src="../bilder/customers-users-concept/b7-known-person.png" style="max-height:108mm"></p>

<p><img alt="Zurücksetzen, wenn kein Passwort erlaubt ist" src="../bilder/customers-users-concept/c3-reset-passkey-only.png" style="max-height:108mm"></p>

<p><img alt="Zurücksetzen: E-Mail ging nicht raus" src="../bilder/customers-users-concept/c4-reset-failed.png" style="max-height:108mm"></p>

<div style="break-before:page"></div>

### Nicht empfohlene Varianten

<p><img alt="Variante sofort löschen" src="../bilder/customers-users-concept/v1-delete-at-once.png" style="max-height:108mm"></p>

<p><img alt="Variante Startpasswort" src="../bilder/customers-users-concept/v2-start-password.png" style="max-height:108mm"></p>

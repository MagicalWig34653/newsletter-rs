# Konzept: Alles einem anderen Kunden zuweisen; Kunden und Personen von Anfang bis Ende

Karten 8466046A, 2599BBF6, A47DE3A2. Stand 19.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.**
Alle Bilder zeigen erfundene Beispieldaten. Seiten 1–10 reichen zum Entscheiden, dahinter stehen alle weiteren Bilder.

## Kurz

- **Zuweisen:** Überall derselbe Knopf **„Anderem Kunden zuweisen“** und derselbe Ablauf: Kunde wählen, lesen was
  mitgeht und was sich ändert, „Zuweisen“. Ganz oder gar nicht, mit Eintrag im Protokoll beider Kunden.
- **Kunde löschen:** erst **Stilllegen** (umkehrbar), dann **Endgültig löschen**.
- **Person:** eine Seite je Person mit allen Kunden, Zurücksetzen und Sperren. Anlegen auch ohne Einladungsmail.

## Fragen (bitte je Nummer Ja oder Nein)

**Zuweisen:** die früheren Fragen 1–7 sind entschieden (Lino 19.12.: ohne Review bauen), siehe [assign.md](assign.md).

**Kunden und Personen**

8. Eine Seite je Person mit Kunden und Gruppen, Zurücksetzen und Sperren? Empfehlung: **ja**.
9. Kunde löschen in zwei Schritten (erst stilllegen, dann endgültig)? Empfehlung: **ja**.
10. Ein stillgelegter Kunde bleibt liegen, bis ihn jemand löscht (keine Frist)? Empfehlung: **ja**.
11. Einwilligungs-Nachweise vor dem Löschen herunterladen, dem Kunden geben, im System nichts behalten?
    Empfehlung: **ja**. Bei Nein: drei Jahre gesperrt aufbewahren (etwa 3–4 Stunden mehr Bau).
12. Personen, die nur beim gelöschten Kunden sind, mitlöschen (mit Namen in der Rückfrage)? Empfehlung: **ja**.
13. Beim Löschen auch Fotos aus schon verschickten Mails entfernen? Empfehlung: **ja**.
14. Endgültig löschen auch im Assistenten, nur mit Code per E-Mail? Empfehlung: **ja**.
15. Ohne E-Mail reicht der Link zum Weitergeben (kein Startpasswort)? Empfehlung: **ja**.
16. Gibt der Assistent den Einrichtungslink **nicht** aus (er bliebe im Chatverlauf)? Empfehlung: **ja**.
17. Fällt beim Zurücksetzen mit dem neuen Link alles Alte weg (Passwort und Passkeys)? Empfehlung: **ja**.
18. Siehst du in „Personen & Rechte“ bei einer anderen Person den Knopf „Neuen Einrichtungslink schicken“? Bei Nein
    läuft ein Stand vor 0.5.0 und es fehlt ein Update.

## Teil A: Einem anderen Kunden zuweisen

Steht vollständig in [assign.md](assign.md) (Inventar, Ablauf, MCP, Bauschnitt, Bilder).

## Teil B: Kunden und Personen

### Person (8466046A)

Die Seite je Person zeigt jeden Kunden mit seinen Gruppen. „Kunde hinzufügen“, „Entfernen“ und „Anderem Kunden
zuweisen“ stehen dort; der Zuweisen-Dialog ist der aus [assign.md](assign.md). Den letzten Kunden entfernen heißt sperren
(umkehrbar). Wer nur einen Kunden verwaltet, sieht dessen Gruppen.

| Rechner | Handy |
|---|---|
| ![Seite der Person](../bilder/lifecycle-concept/10-person-desktop.png) | ![Seite der Person](../bilder/lifecycle-concept/10-person-phone.png) |

### Kunde löschen (2599BBF6)

**Schritt 1, Stilllegen:** keine Anmeldungen und Versände mehr, Abmelde-Links gehen weiter, alle Daten bleiben,
„Wieder einschalten“ stellt alles her. **Schritt 2, Endgültig löschen:** nur bei stillgelegten, mit Namen eintippen,
ganz oder gar nicht. Gelöscht: Empfänger samt Nachweisen (vorher herunterladbar), Entwürfe, Versände, Berichte,
Fotos, Formulare, Tags, Gruppen, eigene Adresse, Mailserver, Website- und Bot-Schutz-Schlüssel, Texte der
Bestätigungs-Mails (eigene Vorlagen gibt es nicht), Protokoll des Kunden. Wer weitere Kunden hat, verliert nur diesen.
Der erste Kunde ist nicht löschbar. Wer etwas behalten will, weist es vorher zu.

| Rechner | Handy |
|---|---|
| ![Endgültig löschen](../bilder/lifecycle-concept/04-delete-confirm-desktop.png) | ![Endgültig löschen](../bilder/lifecycle-concept/04-delete-confirm-phone.png) |

**Wie lange Nachweise?** Die DSGVO nennt keine feste Frist. Man muss die Einwilligung belegen können, solange man
sich darauf beruft, und danach gegen Ansprüche, üblich drei Jahre (§ 195 BGB). Verantwortlich ist der Kunde
(Einschätzung, keine Rechtsberatung). Die heutige Empfänger-Liste zum Herunterladen reicht als Nachweis nicht (ohne
IP und Fassung des Textes), darum ein eigener Download.

### Ohne Einladungsmail, Zugang zurücksetzen (A47DE3A2)

Haken „Per E-Mail schicken“ weg, dann zeigt die Seite den Link (48 Stunden, einmal). Den Link gibt es nur, solange der
Zugang nie eingerichtet war. „Zugang zurücksetzen“ ist der heutige Knopf unter klarem Namen; ein Passwort bietet der
Link nur, wenn es für die Person erlaubt ist (bei Personen, die alle Kunden verwalten, nur mit zweiter Stufe). Der
Knopf steckt seit 0.5.0 in jeder Fassung; welche bei dir läuft, sehe ich nicht (Frage 18).

| Rechner | Handy |
|---|---|
| ![Anlegen ohne E-Mail](../bilder/lifecycle-concept/08-invite-without-mail-desktop.png) | ![Anlegen ohne E-Mail](../bilder/lifecycle-concept/08-invite-without-mail-phone.png) |

Im Assistenten geht alles davon mit denselben Rechten und Protokoll: Kunden anlegen, umbenennen, stilllegen,
einschalten, Nachweise laden, löschen (Frage 14); Personen auflisten, anlegen, Gruppen, hinzufügen, zuweisen,
entfernen, sperren, entsperren, zurücksetzen. Ausnahme: den Link ausgeben (Frage 16).

## Größe und Reihenfolge

Schätzung für den Bau durch Agenten, je mit Tests (erst rot), E2E, Bildern und Gegenlesen:

| Schritt | Größe | Zeit | Inhalt |
|---|---|---|---|
| 1 Person (8466046A) | M | 3–5 h | Seite je Person; vorhandenen Entwurf anpassen |
| 2–4 Zuweisen | L | siehe assign.md | Bauschnitt dort |
| 5 Ohne Mail, Zurücksetzen (A47DE3A2) | S | 2–4 h | Haken, Link, Assistent |
| 6 Kunden löschen (2599BBF6) | L | 9–13 h | Stilllegen, Download, Löschen, Assistent |

**Empfehlung:** in dieser Reihenfolge; nach 1 und 2 sind deine zwei Wünsche (Person und Empfänger) nutzbar.

---

## Anhang: weitere Bilder

### Personen

| Rechner | Handy |
|---|---|
| ![Kunde hinzufügen](../bilder/lifecycle-concept/10c-add-customer-desktop.png) | ![Kunde hinzufügen](../bilder/lifecycle-concept/10c-add-customer-phone.png) |
| ![Kunde hinzugefügt](../bilder/lifecycle-concept/10d-customer-added-desktop.png) | ![Kunde hinzugefügt](../bilder/lifecycle-concept/10d-customer-added-phone.png) |
| ![Person zuweisen](../bilder/lifecycle-concept/10e-move-desktop.png) | ![Person zuweisen](../bilder/lifecycle-concept/10e-move-phone.png) |
| ![Letzten Kunden entfernen](../bilder/lifecycle-concept/10f-last-customer-desktop.png) | ![Letzten Kunden entfernen](../bilder/lifecycle-concept/10f-last-customer-phone.png) |
| ![Gesperrt](../bilder/lifecycle-concept/10g-blocked-desktop.png) | ![Gesperrt](../bilder/lifecycle-concept/10g-blocked-phone.png) |
| ![Ohne Recht über alle Kunden](../bilder/lifecycle-concept/10h-other-customers-desktop.png) | ![Ohne Recht über alle Kunden](../bilder/lifecycle-concept/10h-other-customers-phone.png) |
| ![Seite lädt](../bilder/lifecycle-concept/16-loading-desktop.png) | ![Seite lädt](../bilder/lifecycle-concept/16-loading-phone.png) |
| ![Laden fehlgeschlagen](../bilder/lifecycle-concept/17-load-error-desktop.png) | ![Laden fehlgeschlagen](../bilder/lifecycle-concept/17-load-error-phone.png) |
| ![Nicht freigegeben](../bilder/lifecycle-concept/18-no-access-desktop.png) | ![Nicht freigegeben](../bilder/lifecycle-concept/18-no-access-phone.png) |
| ![Variante B Knöpfe auf der Karte](../bilder/lifecycle-concept/v1-buttons-on-card-desktop.png) | ![Variante B Knöpfe auf der Karte](../bilder/lifecycle-concept/v1-buttons-on-card-phone.png) |

### Kunden löschen

| Rechner | Handy |
|---|---|
| ![Kundenliste](../bilder/lifecycle-concept/01-customers-desktop.png) | ![Kundenliste](../bilder/lifecycle-concept/01-customers-phone.png) |
| ![Stilllegen](../bilder/lifecycle-concept/02-archive-confirm-desktop.png) | ![Stilllegen](../bilder/lifecycle-concept/02-archive-confirm-phone.png) |
| ![Stillgelegt](../bilder/lifecycle-concept/03-archived-desktop.png) | ![Stillgelegt](../bilder/lifecycle-concept/03-archived-phone.png) |
| ![Noch nicht löschbar](../bilder/lifecycle-concept/05-delete-blocked-desktop.png) | ![Noch nicht löschbar](../bilder/lifecycle-concept/05-delete-blocked-phone.png) |
| ![Gelöscht](../bilder/lifecycle-concept/05b-deleted-desktop.png) | ![Gelöscht](../bilder/lifecycle-concept/05b-deleted-phone.png) |
| ![Nur der erste Kunde](../bilder/lifecycle-concept/05c-only-first-desktop.png) | ![Nur der erste Kunde](../bilder/lifecycle-concept/05c-only-first-phone.png) |
| ![Alter Abmelde-Link](../bilder/lifecycle-concept/06-old-link-desktop.png) | ![Alter Abmelde-Link](../bilder/lifecycle-concept/06-old-link-phone.png) |
| ![Anmeldeseite stillgelegt](../bilder/lifecycle-concept/06b-signup-paused-desktop.png) | ![Anmeldeseite stillgelegt](../bilder/lifecycle-concept/06b-signup-paused-phone.png) |
| ![Variante B sofort löschen](../bilder/lifecycle-concept/v2-delete-at-once-desktop.png) | ![Variante B sofort löschen](../bilder/lifecycle-concept/v2-delete-at-once-phone.png) |

### Anlegen und Zurücksetzen

| Rechner | Handy |
|---|---|
| ![Anlegen mit E-Mail](../bilder/lifecycle-concept/07-invite-desktop.png) | ![Anlegen mit E-Mail](../bilder/lifecycle-concept/07-invite-phone.png) |
| ![Link zum Weitergeben](../bilder/lifecycle-concept/09-link-once-desktop.png) | ![Link zum Weitergeben](../bilder/lifecycle-concept/09-link-once-phone.png) |
| ![Noch nicht eingerichtet](../bilder/lifecycle-concept/10b-person-pending-desktop.png) | ![Noch nicht eingerichtet](../bilder/lifecycle-concept/10b-person-pending-phone.png) |
| ![Zurückgesetzt](../bilder/lifecycle-concept/11-reset-sent-desktop.png) | ![Zurückgesetzt](../bilder/lifecycle-concept/11-reset-sent-phone.png) |
| ![Ohne erlaubtes Passwort](../bilder/lifecycle-concept/11b-reset-passkey-only-desktop.png) | ![Ohne erlaubtes Passwort](../bilder/lifecycle-concept/11b-reset-passkey-only-phone.png) |
| ![E-Mail ging nicht raus](../bilder/lifecycle-concept/11c-reset-failed-desktop.png) | ![E-Mail ging nicht raus](../bilder/lifecycle-concept/11c-reset-failed-phone.png) |
| ![Variante B Startpasswort](../bilder/lifecycle-concept/v3-start-password-desktop.png) | ![Variante B Startpasswort](../bilder/lifecycle-concept/v3-start-password-phone.png) |

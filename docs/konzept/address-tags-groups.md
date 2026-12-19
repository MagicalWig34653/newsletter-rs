# Konzept: Tags für die Newsletter-Zuordnung, Gruppen zum Ordnen (Karte BD23868F)

Stand 19.12.2026. **Nur Entwurf, nichts davon ist gebaut.** Alle Bilder sind Mockups mit erfundenen Beispieldaten.

## 1. Empfehlung in Kürze

- **Jeder Newsletter hat genau einen Tag**, der mit ihm entsteht und so heißt wie er. Wer den Tag trägt, bekommt den
  Newsletter. Weitere Tags wie „Kartenverkauf“ bleiben Merkmale ohne Newsletter.
- **Gespeichert wird die Zuordnung nur einmal:** Beim Newsletter-Tag ist es das vorhandene Abo (mit Einwilligung,
  Zeitpunkt, Abmeldelink). Der Tag ist nur dessen sichtbare Form, keine zweite Liste daneben.
- **Tag setzen** fragt: mit Bestätigungs-Mail (vorausgewählt, mit Anzahl der Mails) oder ohne (sofort, protokolliert).
- **Gruppen** sind reine Ordner für Adressen: links in der Leiste, als Filter, ohne jede Wirkung auf den Versand.
- Die Benutzergruppen mit Rechten heißen in der Oberfläche künftig **„Rollen“**, damit nichts verwechselt wird.

## 2. Abgleich mit dem, was es schon gibt

| Vorhanden | Folge für diesen Entwurf |
|---|---|
| Konzept Mehrfach-Newsletter: Zuordnung als Abo je Person und Newsletter, Filter und Marken je Newsletter | Abo bleibt als Nachweis. Die Marken und der Filter „Newsletter“ werden zu **einer** Spalte und **einem** Filter „Tag“. |
| Entwürfe 16/17 dort (Tabelle der Abos, „Zu weiterem Newsletter einladen“) | Entfallen. Die Karte „Tags“ an der Adresse ersetzt sie, sonst gäbe es zwei Wege. |
| Stufe C (öffentliche Wege je Newsletter, noch offen) | Unverändert: Anmelden und Abmelden arbeiten weiter auf dem Abo. |
| Stufe D (Newsletter in der Verwaltung, noch nicht gebaut) | Ändert sich: Beim Anlegen entsteht der Tag mit; Umbenennen benennt ihn mit um. Vorher muss der Stand je Newsletter im Abo geführt werden (heute noch an der Person). |
| Versand an einen Tag (Karte 03B32A13, gebaut) | Bleibt für Tags ohne Newsletter. Ein Newsletter-Tag taucht in der Empfängerwahl nicht ein zweites Mal auf, dafür wählt man den Newsletter. |
| Von Hand gesetzte Tags bekommen heute beim Versand an einen Tag nichts (Entscheidung 18.12.) | Lino will „ohne Bestätigung“ auch zum Nachtragen nach dem Mailchimp-Umzug. Dafür müsste die Zuordnung zählen: **Frage 2**. |
| Vormerken über Website oder Formular setzt nur einen Tag, nie ein Abo | Gilt weiter. Formulare setzen keine Newsletter-Tags. |
| „Empfänger abmelden“ an der Adresse | Geht im Entfernen des Newsletter-Tags auf (**Frage 4**), kein zweiter Knopf. |

## 3. Die offenen Punkte aus der Karte

**Ein Tag für mehrere Newsletter oder mehrere Tags je Newsletter?** Weder noch: genau einer je Newsletter. Sonst ist
beim Abmeldelink unklar, was endet, und eine Einwilligung würde für mehrere Zwecke gelten.

**Was passiert beim Entfernen eines Tags?** Bei einem Tag ohne Newsletter verschwindet nur der Tag, der Nachweis einer
Eintragung bleibt. Bei einem Newsletter-Tag fragt die Verwaltung nach dem Grund:

- *Falsch zugeordnet:* kein Abo mehr, später wieder setzbar. Ein noch offener Bestätigungslink wird ungültig.
- *Die Person möchte das nicht mehr:* zählt als Abmeldung.

**Was passiert beim Abmelden durch die Person?** Der Newsletter-Tag gilt nicht mehr; an der Adresse steht er
durchgestrichen mit „Selbst abgemeldet am …“. Er zählt nicht im Filter und nicht beim Versand. Andere Tags und
Gruppen bleiben. **Kein Weg in der Verwaltung hebt das auf**, auch keine Bestätigungs-Mail; wieder anmelden kann sich
nur die Person selbst. „Von allen abmelden“: **Frage 6**.

**Name „Gruppen“:** Adressgruppen heißen „Gruppen“ (Linos Wort), die Benutzergruppen mit Rechten heißen in der
Oberfläche „Rollen“ (**Frage 5**). Nur die Beschriftung ändert sich.

## 4. Tag setzen

| Adresse ist | Mit Bestätigungs-Mail | Ohne Bestätigung |
|---|---|---|
| bestätigt | Mail; Tag wartet bis zum Klick | gilt sofort |
| noch nie bestätigt | Mail | übersprungen (**Frage 3**) |
| selbst abgemeldet (bei diesem Newsletter) | übersprungen | übersprungen |
| unzustellbar | übersprungen | übersprungen |
| hat den Tag schon | übersprungen | übersprungen |

- Vor dem Absenden stehen die Anzahl der Mails und die übersprungenen Adressen mit Grund im Dialog.
- Die Wahl gilt einzeln und für alle markierten Adressen, auch für „alle Treffer dieses Filters“.
- **Protokoll bei „ohne Bestätigung“:** wer, wann, welche Adresse, welcher Tag und Newsletter, „ohne Bestätigung
  zugeordnet“. Es steht im Verlauf der Adresse, im Protokoll und in der heruntergeladenen Tabelle und wird nirgends als
  bestätigte Einwilligung ausgegeben.
- Ein Tag ohne Newsletter fragt genauso, sofern Frage 2 mit Ja beantwortet wird; die Mail ist dann die vorhandene
  Mail des Tags.
- Die Mails laufen über die vorhandene Drosselung des Mailservers; der Bestätigungslink verfällt wie bisher.

## 5. Gruppen, Filter, Rechte, Assistent

- Eine Adresse kann in mehreren Gruppen sein. Gruppen gehören zum Kunden. Löschen entfernt nur die Gruppe, keine Adresse.
- Ein Klick in der Leiste öffnet die Empfängerliste mit gesetztem Gruppenfilter, keine eigene zweite Liste. Anlegen über
  „+“ in der Leiste, Umbenennen und Löschen in der gefilterten Ansicht.
- Filter Tag, Gruppe, Status und Suche wirken zusammen; bei einem Newsletter-Tag meint „Status“ den Stand in diesem
  Newsletter. „Als Tabelle herunterladen“ nimmt die gefilterte Liste.
- **Rechte (keine neuen):** ansehen wie bisher die Empfänger; Newsletter-Tag setzen: Adressen ändern für diesen
  Newsletter; andere Tags und Gruppen: Adressen ändern für alle Newsletter; Tags anlegen wie bisher.
- **Assistent:** dieselben Funktionen; beim Tag setzen muss er die Wahl nennen, ohne Angabe gilt „mit Mail“, und er nennt
  vorher die Anzahl.
- **Import:** Die Tag-Spalte der Mailchimp-Datei wird heute nicht übernommen. Vorschlag für später; bis dahin reicht
  „markieren und ohne Bestätigung zuordnen“.
- **Laden und Fehler:** die vorhandenen Platzhalter und die Fehlerkarte mit „Erneut versuchen“, nichts Neues.

## 6. Bau (erst nach dem Ja)

1. Stand je Newsletter im Abo führen (gehört zu Stufe D), Tag je Newsletter.
2. Tag setzen/entfernen mit beiden Wegen, Protokoll, Sammelaktionen.
3. Gruppen (zwei neue Tabellen `contact_groups`, `contact_group_members`), Leiste und Filter.
4. Umbenennung zu „Rollen“, Assistent.

Geschätzt 3 bis 4 Bau-Aufträge. Jeweils Test zuerst rot und E2E gegen MariaDB und Mailpit, dabei der Nachweis, dass
Gruppen am Versand nichts ändern. Danach Konzept Mehrfach-Newsletter und die Karten CD5DB3F6/326E3BDA nachführen.

## 7. Fragen an Lino

1. **Soll jeder Newsletter genau einen eigenen Tag haben?** Empfehlung: Ja. (Bild „Seite Tags“)
2. **Soll eine Adresse, der du einen Tag wie „Kartenverkauf“ ohne Bestätigung gibst, die Mails an diesen Tag bekommen?**
   Heute bekommt sie nichts. Empfehlung: Ja, für neu gesetzte; früher von Hand gesetzte bleiben ohne Mail. (Bild
   „ohne Bestätigung“)
3. **Darfst du Adressen, die noch nie selbst bestätigt haben, ohne Bestätigung zuordnen?** Empfehlung: Nein, sie werden
   übersprungen; mit Mail geht es. (Bild „ohne Bestätigung“)
4. **Beim Entfernen nach dem Grund fragen („falsch zugeordnet“ oder „möchte das nicht mehr“)?** Empfehlung: Ja. Die
   Alternative, jedes Entfernen als Abmeldung zu zählen, macht Fehlgriffe unumkehrbar. (Bild „Tag entfernen“)
5. **Dürfen die Benutzergruppen mit Rechten künftig „Rollen“ heißen?** Empfehlung: Ja.
6. **Soll „Von allen abmelden“ auch Tags wie „Kartenverkauf“ beenden?** Empfehlung: Ja, „alle“ heißt alle Mails.

## 8. Mockups

<div style="break-inside:avoid">
<h3>Empfängerliste</h3>
<p><b>Hier prüfen:</b> Gruppen links in der Leiste, Filter „Tag“ und „Gruppe“, Newsletter-Tags mit Briefsymbol, gestrichelt = wartet auf Bestätigung. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/01-list-desktop-light.png" alt="01-list, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/01-list-phone-light.png" alt="01-list, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/01-list-desktop-dark.png" alt="01-list, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/01-list-phone-dark.png" alt="01-list, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Mehrere markiert</h3>
<p><b>Hier prüfen:</b> Ein Balken mit den vier Sammelaktionen. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/02-selection-desktop-light.png" alt="02-selection, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/02-selection-phone-light.png" alt="02-selection, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/02-selection-desktop-dark.png" alt="02-selection, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/02-selection-phone-dark.png" alt="02-selection, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag setzen mit Bestätigungs-Mail</h3>
<p><b>Hier prüfen:</b> Der Hinweis mit der Anzahl der Mails steht vor dem Absenden, auch auf dem Knopf. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/03-set-with-mail-desktop-light.png" alt="03-set-with-mail, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/03-set-with-mail-phone-light.png" alt="03-set-with-mail, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/03-set-with-mail-desktop-dark.png" alt="03-set-with-mail, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/03-set-with-mail-phone-dark.png" alt="03-set-with-mail, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag setzen ohne Bestätigung</h3>
<p><b>Hier prüfen:</b> Ist klar, dass es protokolliert wird und wer übersprungen wird? (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/04-set-without-mail-desktop-light.png" alt="04-set-without-mail, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/04-set-without-mail-phone-light.png" alt="04-set-without-mail, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/04-set-without-mail-desktop-dark.png" alt="04-set-without-mail, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/04-set-without-mail-phone-dark.png" alt="04-set-without-mail, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Eine Adresse</h3>
<p><b>Hier prüfen:</b> Bei jedem Tag steht, woher er kommt; rechts der Verlauf. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/05-recipient-desktop-light.png" alt="05-recipient, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/05-recipient-phone-light.png" alt="05-recipient, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/05-recipient-desktop-dark.png" alt="05-recipient, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/05-recipient-phone-dark.png" alt="05-recipient, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag entfernen</h3>
<p><b>Hier prüfen:</b> Reichen diese zwei Gründe? (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/06-remove-desktop-light.png" alt="06-remove, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/06-remove-phone-light.png" alt="06-remove, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/06-remove-desktop-dark.png" alt="06-remove, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/06-remove-phone-dark.png" alt="06-remove, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Gruppe (Klick links)</h3>
<p><b>Hier prüfen:</b> Dieselbe Empfängerliste, gefiltert; Umbenennen und Löschen nur hier. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/07-group-desktop-light.png" alt="07-group, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/07-group-phone-light.png" alt="07-group, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/07-group-desktop-dark.png" alt="07-group, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/07-group-phone-dark.png" alt="07-group, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Leere Gruppe</h3>
<p><b>Hier prüfen:</b> Sagt die Seite, was zu tun ist? (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/08-group-empty-desktop-light.png" alt="08-group-empty, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/08-group-empty-phone-light.png" alt="08-group-empty, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/08-group-empty-desktop-dark.png" alt="08-group-empty, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/08-group-empty-phone-dark.png" alt="08-group-empty, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Filter ohne Treffer</h3>
<p><b>Hier prüfen:</b> Rückweg über einen Knopf. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/09-no-match-desktop-light.png" alt="09-no-match, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/09-no-match-phone-light.png" alt="09-no-match, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/09-no-match-desktop-dark.png" alt="09-no-match, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/09-no-match-phone-dark.png" alt="09-no-match, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Neue Gruppe (Name doppelt)</h3>
<p><b>Hier prüfen:</b> Fehler direkt am Feld. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/10-new-group-desktop-light.png" alt="10-new-group, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/10-new-group-phone-light.png" alt="10-new-group, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/10-new-group-desktop-dark.png" alt="10-new-group, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/10-new-group-phone-dark.png" alt="10-new-group, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Seite „Tags“</h3>
<p><b>Hier prüfen:</b> Newsletter-Tags entstehen von selbst, ihre Einstellungen liegen beim Newsletter. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/11-tags-desktop-light.png" alt="11-tags, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/11-tags-phone-light.png" alt="11-tags, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/11-tags-desktop-dark.png" alt="11-tags, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/11-tags-phone-dark.png" alt="11-tags, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Ohne Recht zum Ändern</h3>
<p><b>Hier prüfen:</b> Nur lesen, keine Knöpfe. (Links Rechner, rechts Handy; oben hell, unten dunkel.)</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/12-recipient-read-only-desktop-light.png" alt="12-recipient-read-only, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/12-recipient-read-only-phone-light.png" alt="12-recipient-read-only, phone, light" width="100%"></td></tr><tr><td style="width:74%"><img src="../bilder/address-tags-groups/12-recipient-read-only-desktop-dark.png" alt="12-recipient-read-only, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/12-recipient-read-only-phone-dark.png" alt="12-recipient-read-only, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Menü am Handy</h3>
<p><b>Hier prüfen:</b> Die Gruppen stehen im selben Menü wie am Rechner (links hell, rechts dunkel).</p>
<table><tr><td><img src="../bilder/address-tags-groups/13-menu-phone-light.png" alt="13-menu, phone, light" width="55%"></td><td><img src="../bilder/address-tags-groups/13-menu-phone-dark.png" alt="13-menu, phone, dark" width="55%"></td></tr></table>
</div>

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
| „Empfänger abmelden“ an der Adresse | Geht im Entfernen des Newsletter-Tags auf, mit „auch von allen anderen Newslettern“ (**Frage 4**). Kein zweiter Knopf. |
| Karte „Einwilligung“ an der Adresse (Herkunft, Zeitpunkt, IP-Adresse, Fassung) | Bleibt, mit einem Abschnitt je Newsletter. Bei „ohne Bestätigung“ steht dort „Bestätigt: Nein, ohne Bestätigung zugeordnet von …“. |
| Karte „Vormerkungen“ (Wortlaut und Fassung der Website-Eintragung) und „Verlauf“ | Bleiben unverändert; der Verlauf bekommt die neuen Einträge. |
| „Adresse ändern“ und der Hinweis auf eine wartende neue Adresse | Bleiben unverändert. |
| „Empfänger hinzufügen“ | Bleibt **nur für neue Adressen**, mit Wahl des Newsletters und immer mit Bestätigungs-Mail. Steht die Adresse schon in der Liste, sagt der Dialog das und verlinkt sie; dort gilt „Tag setzen“. So gibt es je Fall genau einen Weg. |
| „Mail erneut senden“ (Entwürfe 16/17) | Bleibt als Knopf beim wartenden Tag an der Adresse, mit den heutigen Grenzen (15 Minuten Abstand, 5 in 24 Stunden). |

## 3. Die offenen Punkte aus der Karte

**Ein Tag für mehrere Newsletter oder mehrere Tags je Newsletter?** Weder noch: genau einer je Newsletter. Sonst ist
beim Abmeldelink unklar, was endet, und eine Einwilligung würde für mehrere Zwecke gelten.

**Was passiert beim Entfernen eines Tags?** Bei einem Tag ohne Newsletter verschwindet nur der Tag, der Nachweis einer
Eintragung bleibt. Bei einem Newsletter-Tag fragt die Verwaltung nach dem Grund:

- *Falsch zugeordnet:* kein Abo mehr, später wieder setzbar. Ein noch offener Bestätigungslink wird ungültig.
- *Die Person möchte das nicht mehr:* zählt als Abmeldung.

**Mehrere Adressen auf einmal entfernen:** „Tag entfernen“ öffnet einen Dialog mit dem Auswahlfeld „Tag“. Zur Wahl
stehen nur Tags, die mindestens eine markierte Adresse hat; der Dialog nennt, wie viele es sind. Ein Tag je Durchgang.
Der Sammelweg kennt nur „falsch zugeordnet“ (wieder setzbar). Eine
Abmeldung auf Wunsch der Person gibt es nur einzeln an der Adresse, damit ein Fehlklick nie viele Adressen
unumkehrbar abmeldet.

**Was passiert beim Abmelden durch die Person?** Der Newsletter-Tag bleibt sichtbar, durchgestrichen mit
„abgemeldet“. Er zählt nicht beim Versand und nicht in der Adresszahl auf der Seite „Tags“. Andere Tags und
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
| wartet schon auf die Bestätigung | übersprungen (erneut senden: Knopf an der Adresse) | übersprungen |

- Vor dem Absenden stehen die Anzahl der Mails und die übersprungenen Adressen mit Grund im Dialog.
- Danach steht über der Liste, was passiert ist: wie viele Mails raus sind, wie viele übersprungen wurden und warum.
  Scheitern einzelne Mails, stehen sie mit „erneut senden“ da. Ohne Mail: „41 Adressen haben jetzt ‚Rezepte‘“.
- Wer beim Warten doch ohne Bestätigung zuordnen will, entfernt den Tag zuerst („falsch zugeordnet“) und setzt ihn neu;
  beides steht im Protokoll.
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
- Filter Tag, Gruppe, Status und Suche wirken zusammen. „Als Tabelle herunterladen“ nimmt die gefilterte Liste.
- **Tag-Filter und Status:** Der Filter auf einen Newsletter-Tag zeigt alle, die mit diesem Newsletter zu tun haben:
  angemeldet, wartend und selbst abgemeldet. „Status“ meint dann den Stand in **diesem** Newsletter, also findet
  „Rezepte“ mit „abgemeldet“ genau die Abgemeldeten.
- **Status ohne gewählten Newsletter** fasst alle zusammen: „angemeldet“, wenn mindestens ein Newsletter läuft; sonst
  „unbestätigt“, wenn einer wartet; sonst „abgemeldet“, wenn von einem abgemeldet. „dauerhaft ausgeschlossen“ und
  „kein Newsletter“ wie heute.
- **Mehrere markieren:** Das Kästchen im Tabellenkopf (am Handy „Alle … auswählen“ über der Liste) nimmt alle Treffer
  des Filters. „Tag setzen“ und „Tag entfernen“ fragen nach dem Tag,
  „In Gruppe“ und „Aus Gruppe“ nach der Gruppe.
- **Handy:** Status, Tag, Gruppe und das Herunterladen liegen hinter einem Knopf „Filter“; gesetzte Filter stehen als
  Marken darunter. So beginnt die Liste auf dem ersten Bildschirm.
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
   „Kartenverkauf ohne Bestätigung“)
3. **Darfst du Adressen, die noch nie selbst bestätigt haben, ohne Bestätigung zuordnen?** Empfehlung: Nein, sie werden
   übersprungen; mit Mail geht es. (Bild „ohne Bestätigung“)
4. **Beim Entfernen nach dem Grund fragen („falsch zugeordnet“ oder „möchte das nicht mehr“)?** Empfehlung: Ja. Die
   Alternative, jedes Entfernen als Abmeldung zu zählen, macht Fehlgriffe unumkehrbar. Der Dialog ersetzt
   den Knopf „Empfänger abmelden“; mehrere auf einmal gelten immer als „falsch zugeordnet“. (Bild „Tag entfernen“)
5. **Dürfen die Benutzergruppen mit Rechten künftig „Rollen“ heißen?** Empfehlung: Ja.
6. **Soll „Von allen abmelden“ auch Tags wie „Kartenverkauf“ beenden?** Empfehlung: Ja, „alle“ heißt alle Mails.

## 8. Mockups

<div style="break-inside:avoid">
<h3>Empfängerliste · hell</h3>
<p><b>Hier prüfen:</b> Gruppen links in der Leiste; Newsletter-Tags mit Briefsymbol, „wartet“ und „abgemeldet“ stehen dabei. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/01-list-desktop-light.png" alt="01-list, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/01-list-phone-light.png" alt="01-list, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Empfängerliste · dunkel</h3>
<p><b>Hier prüfen:</b> Gruppen links in der Leiste; Newsletter-Tags mit Briefsymbol, „wartet“ und „abgemeldet“ stehen dabei. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/01-list-desktop-dark.png" alt="01-list, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/01-list-phone-dark.png" alt="01-list, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Filter am Handy · hell</h3>
<p><b>Hier prüfen:</b> Das öffnet der Knopf „Filter“. Nur Handy.</p>
<p style="text-align:center"><img src="../bilder/address-tags-groups/17-filter-phone-light.png" alt="17-filter, phone, light" width="45%"></p>
</div>
<div style="break-inside:avoid">
<h3>Filter am Handy · dunkel</h3>
<p><b>Hier prüfen:</b> Das öffnet der Knopf „Filter“. Nur Handy.</p>
<p style="text-align:center"><img src="../bilder/address-tags-groups/17-filter-phone-dark.png" alt="17-filter, phone, dark" width="45%"></p>
</div>
<div style="break-inside:avoid">
<h3>Abgemeldete eines Newsletters finden · hell</h3>
<p><b>Hier prüfen:</b> Filter „Rezepte“ und Status „abgemeldet“. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/19-unsubscribed-desktop-light.png" alt="19-unsubscribed, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/19-unsubscribed-phone-light.png" alt="19-unsubscribed, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Abgemeldete eines Newsletters finden · dunkel</h3>
<p><b>Hier prüfen:</b> Filter „Rezepte“ und Status „abgemeldet“. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/19-unsubscribed-desktop-dark.png" alt="19-unsubscribed, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/19-unsubscribed-phone-dark.png" alt="19-unsubscribed, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Mehrere markiert · hell</h3>
<p><b>Hier prüfen:</b> Gruppe „Verein“, alle 48 markiert, vier Sammelaktionen. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/02-selection-desktop-light.png" alt="02-selection, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/02-selection-phone-light.png" alt="02-selection, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Mehrere markiert · dunkel</h3>
<p><b>Hier prüfen:</b> Gruppe „Verein“, alle 48 markiert, vier Sammelaktionen. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/02-selection-desktop-dark.png" alt="02-selection, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/02-selection-phone-dark.png" alt="02-selection, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag setzen mit Bestätigungs-Mail · hell</h3>
<p><b>Hier prüfen:</b> Die Anzahl der Mails steht vor dem Absenden, auch auf dem Knopf. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/03-set-with-mail-desktop-light.png" alt="03-set-with-mail, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/03-set-with-mail-phone-light.png" alt="03-set-with-mail, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag setzen mit Bestätigungs-Mail · dunkel</h3>
<p><b>Hier prüfen:</b> Die Anzahl der Mails steht vor dem Absenden, auch auf dem Knopf. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/03-set-with-mail-desktop-dark.png" alt="03-set-with-mail, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/03-set-with-mail-phone-dark.png" alt="03-set-with-mail, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag setzen ohne Bestätigung (Frage 3) · hell</h3>
<p><b>Hier prüfen:</b> Ist klar, dass es protokolliert wird und wer übersprungen wird? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/04-set-without-mail-desktop-light.png" alt="04-set-without-mail, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/04-set-without-mail-phone-light.png" alt="04-set-without-mail, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag setzen ohne Bestätigung (Frage 3) · dunkel</h3>
<p><b>Hier prüfen:</b> Ist klar, dass es protokolliert wird und wer übersprungen wird? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/04-set-without-mail-desktop-dark.png" alt="04-set-without-mail, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/04-set-without-mail-phone-dark.png" alt="04-set-without-mail, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Kartenverkauf ohne Bestätigung (Frage 2) · hell</h3>
<p><b>Hier prüfen:</b> Sollen diese Adressen die Mails an den Tag bekommen? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/18-set-plain-tag-desktop-light.png" alt="18-set-plain-tag, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/18-set-plain-tag-phone-light.png" alt="18-set-plain-tag, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Kartenverkauf ohne Bestätigung (Frage 2) · dunkel</h3>
<p><b>Hier prüfen:</b> Sollen diese Adressen die Mails an den Tag bekommen? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/18-set-plain-tag-desktop-dark.png" alt="18-set-plain-tag, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/18-set-plain-tag-phone-dark.png" alt="18-set-plain-tag, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Nach dem Absenden · hell</h3>
<p><b>Hier prüfen:</b> Zwei Mails sind gescheitert: Ist klar, was zu tun ist? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/16-bulk-done-desktop-light.png" alt="16-bulk-done, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/16-bulk-done-phone-light.png" alt="16-bulk-done, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Nach dem Absenden · dunkel</h3>
<p><b>Hier prüfen:</b> Zwei Mails sind gescheitert: Ist klar, was zu tun ist? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/16-bulk-done-desktop-dark.png" alt="16-bulk-done, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/16-bulk-done-phone-dark.png" alt="16-bulk-done, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Eine Adresse · hell</h3>
<p><b>Hier prüfen:</b> Tags mit Herkunft, Einwilligung je Newsletter, Vormerkungen, Verlauf. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/05-recipient-desktop-light.png" alt="05-recipient, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/05-recipient-phone-light.png" alt="05-recipient, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Eine Adresse · dunkel</h3>
<p><b>Hier prüfen:</b> Tags mit Herkunft, Einwilligung je Newsletter, Vormerkungen, Verlauf. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/05-recipient-desktop-dark.png" alt="05-recipient, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/05-recipient-phone-dark.png" alt="05-recipient, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag entfernen (Frage 4) · hell</h3>
<p><b>Hier prüfen:</b> Reichen diese zwei Gründe und das Kästchen für alle anderen? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/06-remove-desktop-light.png" alt="06-remove, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/06-remove-phone-light.png" alt="06-remove, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Tag entfernen (Frage 4) · dunkel</h3>
<p><b>Hier prüfen:</b> Reichen diese zwei Gründe und das Kästchen für alle anderen? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/06-remove-desktop-dark.png" alt="06-remove, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/06-remove-phone-dark.png" alt="06-remove, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Bei mehreren entfernen · hell</h3>
<p><b>Hier prüfen:</b> Tag wählen, dann nur „falsch zugeordnet“, nie eine Sammel-Abmeldung. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/15-bulk-remove-desktop-light.png" alt="15-bulk-remove, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/15-bulk-remove-phone-light.png" alt="15-bulk-remove, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Bei mehreren entfernen · dunkel</h3>
<p><b>Hier prüfen:</b> Tag wählen, dann nur „falsch zugeordnet“, nie eine Sammel-Abmeldung. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/15-bulk-remove-desktop-dark.png" alt="15-bulk-remove, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/15-bulk-remove-phone-dark.png" alt="15-bulk-remove, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Empfänger hinzufügen · hell</h3>
<p><b>Hier prüfen:</b> Nur für neue Adressen. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/14-add-recipient-desktop-light.png" alt="14-add-recipient, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/14-add-recipient-phone-light.png" alt="14-add-recipient, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Empfänger hinzufügen · dunkel</h3>
<p><b>Hier prüfen:</b> Nur für neue Adressen. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/14-add-recipient-desktop-dark.png" alt="14-add-recipient, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/14-add-recipient-phone-dark.png" alt="14-add-recipient, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Gruppe (Klick links) · hell</h3>
<p><b>Hier prüfen:</b> Dieselbe Empfängerliste, gefiltert; Umbenennen und Löschen nur hier. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/07-group-desktop-light.png" alt="07-group, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/07-group-phone-light.png" alt="07-group, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Gruppe (Klick links) · dunkel</h3>
<p><b>Hier prüfen:</b> Dieselbe Empfängerliste, gefiltert; Umbenennen und Löschen nur hier. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/07-group-desktop-dark.png" alt="07-group, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/07-group-phone-dark.png" alt="07-group, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Noch keine Gruppe · hell</h3>
<p><b>Hier prüfen:</b> Am Anfang steht in der Leiste „Noch keine Gruppe“ neben dem „+“. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/20-no-groups-desktop-light.png" alt="20-no-groups, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/20-no-groups-phone-light.png" alt="20-no-groups, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Noch keine Gruppe · dunkel</h3>
<p><b>Hier prüfen:</b> Am Anfang steht in der Leiste „Noch keine Gruppe“ neben dem „+“. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/20-no-groups-desktop-dark.png" alt="20-no-groups, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/20-no-groups-phone-dark.png" alt="20-no-groups, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Leere Gruppe · hell</h3>
<p><b>Hier prüfen:</b> Sagt die Seite, was zu tun ist? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/08-group-empty-desktop-light.png" alt="08-group-empty, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/08-group-empty-phone-light.png" alt="08-group-empty, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Leere Gruppe · dunkel</h3>
<p><b>Hier prüfen:</b> Sagt die Seite, was zu tun ist? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/08-group-empty-desktop-dark.png" alt="08-group-empty, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/08-group-empty-phone-dark.png" alt="08-group-empty, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>In Gruppe aufnehmen · hell</h3>
<p><b>Hier prüfen:</b> Ist klar, dass sich am Versand nichts ändert? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/22-add-to-group-desktop-light.png" alt="22-add-to-group, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/22-add-to-group-phone-light.png" alt="22-add-to-group, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>In Gruppe aufnehmen · dunkel</h3>
<p><b>Hier prüfen:</b> Ist klar, dass sich am Versand nichts ändert? Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/22-add-to-group-desktop-dark.png" alt="22-add-to-group, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/22-add-to-group-phone-dark.png" alt="22-add-to-group, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Gruppe löschen · hell</h3>
<p><b>Hier prüfen:</b> Die Rückfrage sagt, was bleibt. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/21-delete-group-desktop-light.png" alt="21-delete-group, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/21-delete-group-phone-light.png" alt="21-delete-group, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Gruppe löschen · dunkel</h3>
<p><b>Hier prüfen:</b> Die Rückfrage sagt, was bleibt. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/21-delete-group-desktop-dark.png" alt="21-delete-group, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/21-delete-group-phone-dark.png" alt="21-delete-group, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Filter ohne Treffer · hell</h3>
<p><b>Hier prüfen:</b> Rückweg über einen Knopf. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/09-no-match-desktop-light.png" alt="09-no-match, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/09-no-match-phone-light.png" alt="09-no-match, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Filter ohne Treffer · dunkel</h3>
<p><b>Hier prüfen:</b> Rückweg über einen Knopf. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/09-no-match-desktop-dark.png" alt="09-no-match, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/09-no-match-phone-dark.png" alt="09-no-match, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Neue Gruppe (Name doppelt) · hell</h3>
<p><b>Hier prüfen:</b> Fehler direkt am Feld. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/10-new-group-desktop-light.png" alt="10-new-group, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/10-new-group-phone-light.png" alt="10-new-group, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Neue Gruppe (Name doppelt) · dunkel</h3>
<p><b>Hier prüfen:</b> Fehler direkt am Feld. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/10-new-group-desktop-dark.png" alt="10-new-group, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/10-new-group-phone-dark.png" alt="10-new-group, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Seite „Tags“ (Frage 1) · hell</h3>
<p><b>Hier prüfen:</b> Newsletter-Tags entstehen von selbst, ihre Einstellungen liegen beim Newsletter. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/11-tags-desktop-light.png" alt="11-tags, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/11-tags-phone-light.png" alt="11-tags, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Seite „Tags“ (Frage 1) · dunkel</h3>
<p><b>Hier prüfen:</b> Newsletter-Tags entstehen von selbst, ihre Einstellungen liegen beim Newsletter. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/11-tags-desktop-dark.png" alt="11-tags, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/11-tags-phone-dark.png" alt="11-tags, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Ohne Recht zum Ändern · hell</h3>
<p><b>Hier prüfen:</b> Nur lesen, keine Knöpfe. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/12-recipient-read-only-desktop-light.png" alt="12-recipient-read-only, desktop, light" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/12-recipient-read-only-phone-light.png" alt="12-recipient-read-only, phone, light" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Ohne Recht zum Ändern · dunkel</h3>
<p><b>Hier prüfen:</b> Nur lesen, keine Knöpfe. Links Rechner, rechts Handy.</p>
<table><tr><td style="width:74%"><img src="../bilder/address-tags-groups/12-recipient-read-only-desktop-dark.png" alt="12-recipient-read-only, desktop, dark" width="100%"></td><td style="width:26%"><img src="../bilder/address-tags-groups/12-recipient-read-only-phone-dark.png" alt="12-recipient-read-only, phone, dark" width="100%"></td></tr></table>
</div>
<div style="break-inside:avoid">
<h3>Menü am Handy · hell</h3>
<p><b>Hier prüfen:</b> Die Gruppen stehen im selben Menü wie am Rechner. Nur Handy.</p>
<p style="text-align:center"><img src="../bilder/address-tags-groups/13-menu-phone-light.png" alt="13-menu, phone, light" width="45%"></p>
</div>
<div style="break-inside:avoid">
<h3>Menü am Handy · dunkel</h3>
<p><b>Hier prüfen:</b> Die Gruppen stehen im selben Menü wie am Rechner. Nur Handy.</p>
<p style="text-align:center"><img src="../bilder/address-tags-groups/13-menu-phone-dark.png" alt="13-menu, phone, dark" width="45%"></p>
</div>

# Aus Kunden werden Newsletter

<style>
  body { font-size: 8.7pt; line-height: 1.28; }
  h2 { margin: 2.8mm 0 1.2mm; }
  table { table-layout: auto; font-size: 8.2pt; margin: 1.5mm 0 3mm; }
  th, td { padding: 1.1mm 1.8mm; }
  p, ul { margin: 1.8mm 0; }
  pre { margin: 1.5mm 0; padding: 2mm 3mm; }
  .picture { break-before: page; margin: 0; }
  .picture img { max-height: 258mm; display: block; margin: 0 auto; }
</style>

Konzept vom 20.12.2026. Noch nichts davon ist gebaut. Alle Namen und Adressen in den Bildern sind erfunden.

**Kurz:** Was heute „Kunde“ heißt, heißt künftig **Newsletter**: eine Anmeldeliste mit allem, was dazugehört.
Newsletter lassen sich in **Gruppen** legen. Rechte gibt es je Newsletter oder je Gruppe. Jeder Newsletter hat
seine eigene Adressliste, eine gemeinsame Liste gibt es nicht. Links, Website-Anbindung und Daten bleiben, wie sie
sind; es wird keine Adresse kopiert und keine Mail verschickt.

## Deine Fragen

Frage 5 ist beantwortet, die anderen sind offen. Antwort reicht so: „alles wie empfohlen“ oder „3 anders: …“.

| # | Frage | Empfehlung | Sonst |
|---|---|---|---|
| 1 | Newsletter-Gruppen nur in einer Ebene, ein Newsletter in höchstens einer Gruppe? (Bild 1, 2, 4) | **Ja.** Jeder sieht auf einen Blick, wer Zugriff hat. | Verschachtelt oder mehrfach: flexibler, aber kaum durchschaubar. |
| 2 | Rechte als **Rollen**, einmal festgelegt, je Person für einen Newsletter oder eine Gruppe vergeben? (Bild 3) | **Ja.** Ersetzt die heutigen Rechte-Gruppen, die je Kunde einzeln gepflegt werden. | Rechte-Gruppen je Newsletter behalten: weniger Umbau, aber jede Änderung mehrfach. |
| 3 | Dieselbe Adresse in zwei Newslettern sind zwei getrennte Einträge, Abmelden gilt nur dort? (Bild 5) | **Ja.** So ist die Datenbank heute schon gebaut. | Ein Knopf „von allen abmelden“: bräuchte doch eine übergreifende Liste. |
| 4 | Wegen deiner Antwort zu 5 sollte niemand nur vorgemerkt sein: angekündigte Mail und 30-Tage-Frist streichen? | **Ja.** Findet die Umstellung doch jemanden, bricht sie ab, ohne etwas zu ändern. | Wie zuerst gedacht: eine Mail mit Einladung, nach 30 Tagen ohne Anmeldung löschen. |
| 5 | Altes „Vormerken“ übergangsweise weiterlaufen lassen? | **Beantwortet: Nein, das war nie in Verwendung.** Es entfällt mit dem Umbau, ohne Übergang. | – |
| 6 | Empfänger zwischen Newslettern verschieben bleibt, nur für den Betreiber, mit Hinweis zur Einwilligung? (Bild 6) | **Ja.** Wird für falsch einsortierte Importe gebraucht. | Streichen: dann nur Export und Import, der Nachweis geht verloren. |
| 7 | Löschen in zwei Stufen: „Stilllegen“ (rückgängig) und „Endgültig löschen“ mit Download vorher, ohne Wartefrist? (Bild 7) | **Ja.** „Stilllegen“ ist schon das Sicherheitsnetz. | Mit 30 Tagen Frist: Sicherheitsnetz, aber Daten bleiben länger als gewollt. |
| 8 | Anmelde-Mails: auf Dauer nur eine Ebene je Newsletter, ohne eigene Texte je Tag (und ohne Vormerk-Mail)? | **Ja.** Tags lösen nie eine Mail aus. | Je Tag eigene Texte behalten, wie im angenommenen Mail-Konzept. |
| 9 | Reihenfolge: erst der Umbau (Schritt 1 und 2), dann die neuen Seiten (Ansichten, Domains, Speichergrenze)? | **Ja.** Sonst werden die Seiten zweimal gebaut. | Parallel: schneller sichtbar, mehr Nacharbeit. |

## Nachtrag: deine vier Wünsche (20.12., 20:10)

An den offenen Fragen ändert das nichts. Gebaut wird es schon auf dem heutigen Stand (Karte 2C527233), der Umbau nimmt es mit.

| Wunsch | So steht es im Konzept |
|---|---|
| Formular ohne Tag | Der Tag je Formular ist freiwillig. Ohne Tag meldet das Formular nur zum Newsletter an. |
| Durch welches Formular? | Jede Adresse hat einen **Anmeldeverlauf**: je Eintragung Datum, Weg (Formular mit Namen, Website-Anbindung, Import, von Hand), Tag und ob eine Mail ging. Ein zweites Formular ergibt eine zweite Zeile. Der Name bleibt lesbar, auch wenn das Formular gelöscht wird. Fehlt die Angabe bei alten Einträgen, steht „Weg nicht bekannt“. |
| Eine Bestätigung je Newsletter | **Tags lösen nie eine Mail aus.** Wer sich erneut anmeldet, solange der Link gilt (7 Tage), auch über ein anderes Formular, bekommt keine zweite Mail; der eine Klick bestätigt alles. Ist der Link abgelaufen, geht bei neuer Anmeldung wieder eine Mail raus, sonst käme die Person nie mehr rein. |
| Notizen | Je Adresse und Newsletter (dieselbe Adresse in zwei Newslettern hat getrennte Notizen), in der Oberfläche und per MCP. Sie gehen beim Verschieben mit, werden beim Löschen gelöscht und stehen nie in einer Mail. |

## Aufbau


```
Newsletter-Gruppe          (freiwillig; regelt nur Ordnung und Zugriff)
└─ Newsletter              (heute: Kunde)
   ├─ Empfänger (mit Anmeldeverlauf und Notizen), Tags, Adressgruppen, Import, Export, Abmeldungen, Sperren
   ├─ Entwürfe, Versände, Berichte
   ├─ Formulare, Website-Schlüssel, Anmeldeseite
   └─ Absender, Mailserver, Adresse in E-Mails, Bilder, Einstellungen
```

**Datenmodell.** Der heutige Kunden-Datensatz *wird* der Newsletter: gleicher Name, gleiche Kennungen, gleiche
Schlüssel. Die zweite, innere Listen-Ebene (heute genau eine Liste je Kunde) bleibt unsichtbar und wird erst in einem
späteren Schritt entfernt. Neu sind Gruppen, Rollen, der Anmeldeverlauf
(ein Eintrag je Eintragung) und die Notizen; beim Formular wird der Tag freiwillig. Keine Gruppe entsteht von selbst.

| Gehört zum Newsletter | Anmerkung |
|---|---|
| Mailserver, Absender, Antwort-Adresse | eigener Server (gehört genau einem) oder gemeinsamer mit eigenem Absender |
| Domain bzw. Adresse in E-Mails | eine Domain gehört genau einem Newsletter |
| Website-Schlüssel, SDK, Formulare, Anmeldeseite, Abmelde- und Bestätigungslinks | alles bleibt gültig |
| Entwürfe, Versände, Bilder und Anhänge | samt Speichergrenze; Vorlagen gibt es heute nicht, es kommen keine dazu |
| Tags, Adressgruppen, Ansichten, Impressum, Datenschutz, Farbe, Texte, Anmelde-Mails, Test-Adressen, Protokoll | |

Eine **Newsletter-Gruppe** hat nur einen Namen: keine eigenen Einstellungen, keine gemeinsame Liste, kein Versand an
die ganze Gruppe.

**Die Seite „Newsletter“** ersetzt die Seite „Kunden“. Gruppen anlegen und Newsletter hineinlegen kann nur der Betreiber, weil sich damit
ändert, wer Adressen sieht. Die bisherigen Adressgruppen bei den Empfängern heißen überall „Adressgruppe“, damit
„Gruppe“ nur eines bedeutet.

## Rechte

- **Zugriff** = Person + Rolle + ein Newsletter *oder* eine Gruppe. Der Betreiber (Superadmin) darf immer alles.
- Eine Gruppen-Rolle gilt für alle Newsletter in der Gruppe, auch für später hinzugefügte. Wird ein Newsletter
  herausgenommen, endet der Zugriff sofort.
- Wer Personen verwalten darf, kann nur dort und nur bis zu den eigenen Rechten Zugriff geben (wie heute).
- Die Rollen in Bild 3 sind Beispiele. Was eine Rolle darf, steht bei der Rolle selbst als kurze Liste in der Oberfläche
  („Adresspflege: Empfänger ansehen, importieren, Tags setzen“; „Verwaltung: zusätzlich Einstellungen, Formulare und
  Personen“). Die Namen und Rechte kommen aus den heutigen Rechte-Gruppen.
- Alle bisherigen Kunden-Rechte werden Newsletter-Rechte. Gleiche Rechte-Gruppen verschiedener Kunden werden zu
  einer Rolle; abweichende behalten ihren Namen mit Zusatz. Ein Test vergleicht je Person vorher und nachher:
  **niemand gewinnt oder verliert ein Recht.**

## Adressliste und Tags

Jeder Newsletter führt seine ganze Liste selbst: Import, Export, Tags, Abmeldungen, unzustellbare und gesperrte
Adressen (Sperrliste). Es gibt keine globale Liste und keine Suche über alle Newsletter. Folge: Eine Auskunfts- oder
Löschanfrage einer Person wird je Newsletter geprüft, und eine unzustellbare Adresse in A ist in B noch unbekannt.

**Tags ohne eigene Bestätigung.** Tags filtern nur, wer unter den Angemeldeten eine Mail bekommt:

| Wer bekommt den Tag (Formular, SDK) | Was passiert |
|---|---|
| Schon angemeldet | Tag sofort, keine Mail |
| Neu oder noch nicht bestätigt | höchstens eine Bestätigung für den Newsletter (Nachtrag); der Tag hängt danach dran, Nachweis wie heute |
| Abgemeldet | wie heute: erst neu bestätigen |
| Unzustellbar oder gesperrt | nichts |
| Ein Mitarbeiter setzt den Tag | nur der Tag, keine Mail |

Der heutige Haken „Bestätigungsmail“ an Tag, Formular und beim Zuordnen entfällt für Tags; „mit Bestätigung“ gibt es nur
noch für die Anmeldung zum Newsletter.

Zu beachten: Wer eine fremde Adresse kennt, kann ihr über das öffentliche Formular ein Thema dazusetzen. Er kann
niemanden neu anmelden.

## Empfänger verschieben

Ersetzt „Anderem Kunden zuweisen“; die Regeln bleiben: nur der Betreiber, Haken zur Einwilligung (nicht vorbelegt,
Bild 6 zeigt ihn nur zur Ansicht gesetzt; ohne Haken geht das Verschieben nicht), bei gleicher
Adresse ein Eintrag (eine Abmeldung bleibt eine Abmeldung, beide Nachweise bleiben), alte Links bleiben gültig, für
eine ganze Liste den Namen eintippen. Entwürfe und andere Dinge lassen sich wie heute mitverschieben.

## Newsletter löschen

Ersetzt die Karte „Kunden löschen“. **Stilllegen:** keine Anmeldung, kein Versand, alle Daten bleiben, jederzeit
zurück. **Endgültig löschen:** nur Betreiber; vorher Zahlen ansehen und Adressen samt Nachweisen herunterladen,
Namen eintippen, mit Passkey oder Passwort bestätigen. Gelöscht werden Adressen, Einwilligungen, Entwürfe,
Versände, Tags, Formulare, Bilder, Domains, Website-Schlüssel und der eigene Mailserver; beim gemeinsamen nur die
Freigabe. Ein Protokolleintrag ohne Adressen bleibt. Laufende Versände werden vorher angehalten. Ein alter
Abmeldelink, der den Server noch erreicht, zeigt: „Diese Liste gibt es nicht mehr, Sie bekommen keine Mails mehr.“

## Leer, gesperrt, Fehler

- Ohne Zugriff taucht ein Newsletter nirgends auf. Ohne jeden Zugriff steht da: „Ihnen ist noch kein Newsletter freigegeben.“
- Noch kein Newsletter: Hinweis mit Knopf „Neuer Newsletter“. Leere Gruppe: „Noch kein Newsletter in dieser Gruppe“.
- Gruppe löschen: die Newsletter bleiben, die Gruppen-Zugriffe enden; die Rückfrage nennt die betroffenen Personen.
- Stillgelegt: bleibt in der Liste als „Stillgelegt“, die Anmeldeseite nimmt nichts an und sagt das.
- Verschieben und Löschen gelingen ganz oder gar nicht; bei einem Fehler bleibt alles, wie es war, mit Meldung.

## Umstellung des Bestands

Jeder Kunde wird eins zu eins ein Newsletter. **Das ist eine Annahme, am Live-Bestand nicht geprüft** (auch nicht
bei der Kubus-Instanz; Live-Systeme fasst das Konzept nicht an). Deshalb prüft die Umstellung vorher selbst: jeder Kunde
hat genau eine innere Liste, und niemand ist nur vorgemerkt (die Kubus-Interessentenliste vom 18.12. ist das Beispiel,
bei dem Vorgemerkte entstehen konnten). Die Prüfung ändert nichts und liefert einen Bericht mit Zahlen je Kunde, den
du beim Update zuerst siehst. Findet sie etwas, **bricht die Umstellung ab, die Instanz bleibt auf dem alten Stand und
läuft normal weiter**; der Bericht nennt, was vorher zu klären ist (z. B. zwei innere Listen eines Kunden zusammenlegen
oder die Vorgemerkten bestätigen oder löschen). Erst danach wird neu gestartet. Der Trockenlauf ist die erste
Aufgabe von Schritt 2. Gebaut wird in Schritten, jeder für sich lauffähig: erst neue
Tabellen und Felder dazu, Altes erst ganz am Ende entfernen.

| # | Inhalt (Größe) | Rückweg auf die alte Version |
|---|---|---|
| 1 | Wort „Newsletter“ in Oberfläche und MCP, Umschalter, Seite „Newsletter“, Gruppen (mittel) | ohne Verlust; die alte Version kennt die Gruppen nicht |
| 2 | Rollen und Zugriff (groß) | Rechte wie am Umstellungstag; später Vergebenes fehlt, bis wieder umgestellt ist |
| 3 | Stilllegen und Löschen (mittel) | möglich; Gelöschtes kommt nur aus der Datensicherung zurück |
| 4 | Tags ohne eigene Bestätigung (mittel) | möglich |
| 5 | Aufräumen: innere Liste und Vormerkung entfernen, Datenbanknamen auf Englisch (mittel) | nur aus der Datensicherung; erst nach längerem Betrieb |

**Vormerken** war nie in Verwendung und entfällt mit dem Umbau, samt eigener Mail. Die Umstellung prüft vorher, dass
niemand nur vorgemerkt ist; sonst bricht sie ab, ohne etwas zu ändern (Frage 4).

## Per MCP (Assistent)

Alles, was die Oberfläche kann, kann der Assistent auch, mit denselben Grenzen: Er hat nie mehr Rechte als das Konto,
mit dem er arbeitet. Eine Funktion gibt es nur einmal, die Oberfläche und der Assistent nutzen dieselbe Stelle im Programm.

| Funktion | Per MCP | Grenze |
|---|---|---|
| Gruppen anlegen, umbenennen, Newsletter hineinlegen oder herausnehmen, Gruppe löschen | ja (`newsletter_groups`, `newsletter_group_save`, `newsletter_group_assign`, `newsletter_group_delete`; schon gebaut) | nur Betreiber; die Gruppe löschen zeigt zuerst die betroffenen Personen |
| Rollen vergeben und entziehen (Person + Rolle + Newsletter oder Gruppe) | ja (Schritt 2) | nur bis zu den eigenen Rechten, wie in der Oberfläche |
| Empfänger verschieben | ja (Schritt 3) | nur Betreiber; die Einwilligung muss ausdrücklich bestätigt werden, es gibt keine Voreinstellung |
| Stilllegen und wieder aktivieren | ja (Schritt 3) | wie in der Oberfläche |
| Endgültig löschen | ja (Schritt 3), aber zweistufig: erst die Zahlen und den Adress-Download abrufen, dann mit dem eingetippten Namen des Newsletters löschen | nur Betreiber; ein Assistent ohne Betreiberrecht wird abgewiesen; statt Passkey zählt der eingetippte Name (wer das strenger will, kann das Löschen für den Assistenten ganz sperren) |

## Website-Anbindung (SDK) und MCP

- Website-Schlüssel, Formular-Nummern und alle öffentlichen Links bleiben. Keine Website muss sich sofort ändern.
- Die Angabe `newsletter:` im SDK wird weiter angenommen. `preregister` entfällt (deine Antwort zu Frage 5).
- MCP: `newsletter` meint künftig die ganze Einheit. `kunde`/`customer` und die alten Werkzeugnamen
  (`kunden`, `customer_*`) gelten eine Version lang als Zweitname. `newsletter_liste`, das heute Versände
  auflistet, heißt dann `campaign_list`.
- Die Verwaltungs-Adressen `/verwaltung/kunden…` werden zusammen mit der Umstellung der Pfade auf Englisch neu.

## Stand „Anmelde-Mails“

Das Konzept für die Mail-Vorlagen hast du um 20:28 angenommen. Gebaut wird es getrennt: je Newsletter und Tag, ohne
Kunden-Ebene, ohne Vormerk-Mail. Ob die Texte je Tag auf Dauer bleiben, ist weiter offen (Frage 8).

**Unabhängig von deiner Antwort nötig:** Tags als Filter (läuft schon); alle Daten eines Newsletters löschen, mit Test.

<p class="picture"><img src="../../target/concept-images/newsletter-list/1-switcher.png" alt="Bild 1: Umschalter"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/2-newsletters.png" alt="Bild 2: Seite Newsletter"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/3-access.png" alt="Bild 3: Zugriff einer Person"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/4-group-confirm.png" alt="Bild 4: Newsletter in eine Gruppe legen"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/5-recipients.png" alt="Bild 5: Adressliste"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/6-move.png" alt="Bild 6: Empfänger verschieben"></p>

<p class="picture"><img src="../../target/concept-images/newsletter-list/7-delete.png" alt="Bild 7: Newsletter löschen"></p>

# Changelog

Format follows [Keep a Changelog](https://keepachangelog.com/de/1.1.0/). `deploy/swarm/update.sh` shows this list
before every update; it is in the image at `/usr/share/newsletter/CHANGELOG.md`.

## [Unveröffentlicht]

### Auch die letzten festen Texte ändern
- Die Mails rund um die Anmeldung in der Verwaltung (Zugangslink, Code, neues Gerät, Sperre, Adresswechsel, Löschcode,
  Test-Mails) und die Seiten ohne Newsletter stehen unter „Mails an Leser“ in der Gruppe „Für die ganze Installation“.
- Wer ohne JavaScript bestätigt oder sich abmeldet, sieht die geänderten Seiten.
- „Mails an Leser“ → „Meldungen im Formular“: jede Meldung der Formulare und der Bot-Prüfung lässt sich umformulieren,
  auch über den Assistenten.
- Unverändert bleibt alles wie bisher. Meldungen, die das Formular selbst zeigt, wirken auf Websites erst, wenn der
  Code dort neu kopiert wird.

### Neu: Speicher für Bilder und PDFs
- „Medien“ zeigt oben, wie viel Speicher belegt ist. Ab 90 % steht dort ein Hinweis; ist er voll, ist Hochladen
  gesperrt, auch für Assistenten, mit einem Satz, was man löschen kann.
- Jeder Newsletter hat 500 MB. Wer alle Newsletter verwaltet, ändert das unter „Newsletter“ → „Bearbeiten“.
- Beim Update ändert sich an vorhandenen Dateien nichts. Wer schon mehr als 500 MB belegt, kann erst nach dem
  Löschen oder mit höherer Grenze wieder hochladen.

### Angehaltener Versand: keine Korrektur geht unbemerkt verloren
- Korrigieren zwei Personen denselben angehaltenen Versand, erfährt die zweite beim Speichern, wer ihn inzwischen
  geändert hat, und wählt „Neu laden“ oder „Meine Fassung behalten“.
- Auf dem Handy verdeckt die Leiste für die Test-Mail dort nicht mehr den Knopf „Speichern“.
- Nach „Speichern“ rückt die Meldung ins Bild, auch auf dem Handy weit unten auf der Seite. Solange sie dort steht,
  klebt die Test-Mail nicht am unteren Rand und auf dem Handy ruht „Speichern“, damit nichts verdeckt ist.

### Jede Leserseite ändern
- Neu unter „Mails an Leser“: „Weitere Seiten“ mit allem, was Leser beim Bestätigen, Abmelden, bei der Vormerkung oder
  bei Störungen sehen, samt Logo, Kontaktzeilen, Knöpfen und Feldbeschriftungen.
- Neu unter „Mails ans Team“: „Hinweis bei vorhandenem Konto“.
- Im Editor steht die Fußzeile unter der Mail, so wie sie verschickt wird. Der Hinweis auf einen fehlenden Abmeldelink
  steht neben dem, was man gerade ändert.
- Auch bei abgeschalteter Anmeldeseite sehen Leser jetzt die Seite „Seite nicht gefunden“ mit den eigenen Worten.
- Was niemand ändert, geht genau wie vorher raus.

### Neu: Löschfristen
- Unter „Einstellungen“ gibt es „Löschfristen“: Nie bestätigte Adressen werden spätestens 30 Tage nach Ablauf des Links
  gelöscht, abgemeldete am Ende des Jahres, das Sie wählen (Vorschlag: das dritte nach der Abmeldung).
- Nach dem Update ist das ausgeschaltet, und es wird nichts gelöscht. Die Seite nennt vorher, wie viele Adressen
  betroffen sind; nach dem Einschalten vergehen mindestens 24 Stunden. Assistenten haben dafür `deletion_periods` und
  `deletion_periods_save`.
- Solange es eingeschaltet ist, nennt die Bestätigungs-Mail die Frist. In eigenen Texten steht dafür der Platzhalter
  „Löschhinweis“ bereit.

### Mein Konto: Assistenten auf einen Blick
- „Angemeldete Geräte“ nennt auch verbundene Assistenten. „Überall außer hier abmelden“, ein neues und ein entferntes
  Passwort trennen sie; die Seite sagt das vorher und nachher. Danach lässt sich ein Assistent neu verbinden.
- „Überall außer hier abmelden“ und „Sperren“ beenden auch offene Links zum Einrichten und für eine neue Anmelde-Adresse.
  Nach dem Entsperren schicken Sie bei Bedarf eine neue Einladung.

### Abmelden, Löschen und Wiederanmelden
- Mails an einen Tag haben unten zwei Links: nur diesen Tag beenden oder vom Newsletter abmelden. Der Abmelde-Knopf des
  Mail-Programms beendet beides.
- Beim endgültigen Löschen verschwindet die Adresse auch aus Protokoll und Zustellnotizen. Das Protokoll nennt
  Empfänger nur noch mit ihrer Nummer, auch in älteren Einträgen.
- „Wieder anmelden“ geht für einzeln markierte Personen und mit der Bestätigung, dass sie darum gebeten haben; das
  Protokoll hält sie fest. Im Assistenten gilt dasselbe, mit höchstens 20 Adressen je Aufruf.
- Zur Einwilligung stehen beim Empfänger jetzt auch der Wortlaut bei mehreren Newslettern und die verschickte
  Bestätigungs-Mail. Die PHP-Bibliothek kann den Wortlaut der eigenen Website mitgeben (`consentText`); ältere Aufrufe
  gelten weiter.

### Alle Mails und Seiten ganz bearbeiten
- Fußzeile unter Newslettern: Grund der Mail mit Abmeldelink, Kontakt, Impressum und Datenschutz stehen im Entwurf als
  Bausteine unter der Mail und lassen sich dort ändern, verschieben oder weglassen. Bei eigenem HTML schreibt
  „Fußzeile bearbeiten“ die übliche Fußzeile in die Mail, danach gehört sie Ihnen. Fehlt der Abmeldelink, sagt der
  Editor das, und die Mail bekommt ihn trotzdem.
- Seiten für Leser: Logo, Kontakt, Impressum und Datenschutz sind Bausteine der Seite, ebenso die festen Sätze des
  Anmeldeformulars und die Liste „Weitere Newsletter“ nach dem Abmelden.
- Neu unter „Mails an Leser“: der Abschnitt „Mails ans Team“ mit „Einladung“ und „Versandbericht“.
- Was niemand ändert, geht genau wie vorher raus. Alles geht auch über den Assistenten.

### Personen im Assistenten auch für einen einzelnen Newsletter
- Wer bei einem Newsletter „Personen verwalten“ darf, kann das jetzt auch im Assistenten: die Personen dieses
  Newsletters ansehen, anlegen, sperren, entsperren, einladen, abmelden, Rollen ändern und entfernen. Es gelten
  dieselben Grenzen wie in der Verwaltung; Personen anderer Newsletter gibt es dort nicht.
- Entfernt der Assistent jemanden aus dem letzten Newsletter, sagt er vorher, dass das den Zugang sperrt, und macht es
  erst nach der Bestätigung. Danach nennt die Antwort die Sperre.

### Neu: nach einem Ausfall nur an die nicht Erreichten noch einmal senden
- Im Bericht eines fertigen Versands stehen die Gescheiterten in drei Gruppen: „Sicher nicht angekommen“, „Unklar“ und
  „Adresse funktioniert nicht“. Ein Knopf schickt dieselbe Mail nur an die sicher nicht Erreichten; die Unklaren erst
  mit gesetztem Haken und Warnung vor einer doppelten Mail. Nicht funktionierende Adressen nie.
- Antwortet der Mailserver noch nicht, wird nichts gesendet. Assistenten haben dafür das Werkzeug `send_unreached`.

### Behoben
- „Empfänger“: Wird der letzte Eintrag der letzten Seite gelöscht oder fällt er durch einen neuen Tag aus dem Filter,
  erscheint die vorherige Seite statt „Noch keine Empfänger“. Auch ein alter Link auf eine Seite, die es nicht mehr
  gibt, führt zur letzten vorhandenen.
- Bricht die Verbindung ab, nachdem die Mail schon übergeben war, wird sie nicht mehr von selbst noch einmal geschickt
  (bisher bis zu dreimal). Die Person gilt als „unklar“.
- Lehnt der eigene Versandserver ab, steht im Bericht nicht mehr, der Mailserver des Empfängers habe abgelehnt.
- Für denselben Stand einer Person steht überall dasselbe Wort: „unbestätigt“ und „dauerhaft ausgeschlossen“ auch in
  der Import-Vorschau, am Tag in der Empfängerliste, beim Versand unter „nicht dabei“ und in den Antworten des
  Assistenten (vorher unter anderem „wartend“, „wartet“, „noch nicht bestätigt“, „nicht mehr erreichbar“). Auch die Hinweise zu einer Person und der Dialog
  „Adresse ändern“ sagen „kein Newsletter“ und „unbestätigt“.
- Eine E-Mail-Adresse ohne Punkt hinter dem @ (z. B. „info@praxisde“) wird jetzt auch beim Anlegen eines Mailservers
  über Assistent oder Schnittstelle abgelehnt, und bei „Antworten gehen an“ auch bei den Absendern.
- Ist ein Entwurf nicht gespeichert, steht darin nicht mehr „Bitte später noch einmal versuchen“ direkt vor dem Satz,
  dass das Speichern von selbst erneut versucht wird.
- KI-Hilfe: Wird das Fenster geschlossen, während Claude noch arbeitet, erscheint die alte Antwort beim nächsten Öffnen
  nicht mehr. Bisher konnte „Übernehmen“ dann die ganze Mail ersetzen.
- Wer den Versand auf eine Uhrzeit plant, die es wegen der Zeitumstellung nicht gibt, liest jetzt, dass die Uhr an dem
  Tag von 2 auf 3 Uhr springt.

## [1.3.0] – 2026-12-31

### Verbessert: „Domains & Website“ und Felder der Verwaltung
- Die Ränder von Eingabe- und Auswahlfeldern sind in der ganzen Verwaltung deutlicher zu sehen.
- Auf „Domains & Website“ gibt es nur noch einen hervorgehobenen Knopf, „Domain hinzufügen“.
- „CNAME“ und „Reverse-Proxy“ sind erklärt; statt „Namensdienst“ steht da, was nicht geklappt hat.
- Vor dem ersten Absender steht bei der Unterschrift „folgt später“ statt „nicht bestätigt“.

### Alle Mails an Leser ganz änderbar
- Auch „Willkommens-Mail“, „Neuer Abmelde-Link“ und „Schon angemeldet“ lassen sich jetzt wie die Bestätigungs-Mail
  ganz bearbeiten: Logo, Fußzeilen und jede feste Zeile. Unveränderte Mails gehen genau wie vorher raus.
- Fehlt der Abmelde-Link, sagt der Editor das vor dem Übernehmen.
- Behoben: Ein eigenes Logo-Bild in diesen Mails kommt auch in der verschickten Mail an.
- Behoben: Bei mehreren Newslettern nimmt „Neuer Abmelde-Link“ Beschriftung und Hilfszeile aus den Bausteinen, je
  Newsletter einmal; Vorschau und Test-Mail zeigen das so, wie die Mail hinausgeht.
- Behoben: „Neuer Abmelde-Link“ wird nur noch einmal angeboten, für alle Newsletter. Änderungen an der Mail eines
  zweiten Newsletters kamen nie an.

### Behoben: Logo am Handy und bei großer Breite
- „Rechts“ steht auch am Handy rechts.
- Ein groß eingestelltes Logo bleibt in der Mail: Es wird nie breiter als die Karte und wird am Handy mit dem
  Bildschirm kleiner. „Gestalten“ zeigt das so.

### Übersicht „Ausführlich“: alle Zahlen wieder offen
- Zahlen, Verläufe und der letzte Versand stehen sofort da; „Zeitraum“ und „Anpassen“ brauchen kein Aufklappen mehr.
- „Angefangen“ mit „Weiterschreiben“ ist eine Kachel: verschieben, entfernen und zurückholen wie jede andere. Eigene
  Anordnungen bleiben, die Kachel kommt dort einmal oben dazu.

### Behoben: Logo und Fuß in „Text ändern“, Logo bleibt oben
- „Text ändern“ unter „Mails an Leser“ zeigt jede Mail und Seite mit Logo und Fuß, so wie sie bei den Lesern ankommt.
  Bei einer eigenen HTML-Mail steht der Fuß darunter, den der Versand anhängt.
- Auch am Handy sehen Sie dort die Mail oder Seite so breit wie bei den Lesern, als Ganzes verkleinert. Der Hinweis
  darüber nennt, wo Sie Logo und Fuß ändern.
- Ein Logo oben in der Bestätigungs-Mail bleibt bündig an der Oberkante, was Sie auch ändern (Bild, Breite,
  Ausrichtung, Link). „Links“ hält die halbe Logobreite Abstand, „Mittig“ und „Rechts“ verschieben es nur zur Seite.
  Mails, in denen beim Logo oben schon eine Ausrichtung gewählt war, sitzen nach dem Update wieder oben.

### HTML-Vorlage: Adresse der Website wird vorgeschlagen
- Das Feld „Aussehen Ihrer Website: Adresse der Seite“ schlägt alle eingetragenen Websites vor; bei genau einer steht
  sie schon darin. Unterseiten lassen sich weiter eintippen. Geladen wird erst mit „Aussehen laden“.

### Neu: Entwurf eines Formulars auf der echten Seite ansehen
- „Auf der echten Seite ansehen“ gibt Ihnen einen Link zu einer Seite Ihrer Website. Dort steht eine Stunde lang der
  Entwurf, nur für den, der den Link öffnet; alle anderen sehen das veröffentlichte Formular.
- Absenden verschickt dort nichts und trägt niemanden ein. Eine Zeile oben auf der Seite sagt, was Sie sehen und bis wann.
- Der KI-Assistent kann den Link ebenfalls geben.

### Verbessert: Code für die Website
- Der Code für „Felder auf der Website“ ist kürzer. Bereits eingebaute Codes funktionieren unverändert weiter.
- Bei „Felder aus dem Newslettersystem“ ist der Platz für das Formular reserviert, die Seite springt beim Laden nicht.
- Im Editor bleiben die Knöpfe am unteren Rand sichtbar, und überholte Meldungen verschwinden von selbst.

### Entwürfe als Kacheln oder Liste
- Unter „Entwürfe“ wählen Sie „Kacheln“ oder „Liste“; jeder Entwurf zeigt eine kleine Vorschau seiner Mail. Die Wahl
  merkt sich der Browser. Dazu stehen Empfänger, Stand der Test-Mail und „Geändert von“ da, auch für den KI-Assistenten.
- Die kleine Vorschau lädt nichts nach: Bilder erscheinen als graue Fläche in ihrer Größe.

### Filtern in „Versände“, „Personen“, „Tags“ und „Formulare“
- Oben in jeder dieser Listen: Suchfeld, „+ Filter“, Chips, ein Satz mit der Trefferzahl und gespeicherte Ansichten,
  wie unter „Empfänger“. „Versände“ nach Zeitraum, Zustand und Tag, „Personen“ nach Rolle und Zustand, „Formulare“ nach
  Bestätigungs-Mail, „Tags“ nach Name.
- Passt nichts, sagt die Liste, woran es liegt, und bietet den nächsten Schritt an.
- Der Assistent nimmt in diesen Listen dieselben Filter an.
- „Zustand: Aktiv“ bei Personen meint, was die Liste „aktiv“ nennt; wer den Zugang noch nicht eingerichtet hat, findet
  sich unter „Noch nicht eingerichtet“.

### Fehler behoben: Bestätigungs-Mail steht im Editor so, wie sie ankommt
- „Mittig“ und „Rechts“ beim Logo sind jetzt auch beim Gestalten zu sehen, und beim Logo oben ist keine Ausrichtung
  mehr gedrückt, die es gar nicht hat.
- „Falls der Knopf nicht geht“ kommt in der Mail an, egal wo die Zeile steht. Ohne Knopf sagt der Editor, dass sie fehlt.
- Fehlt der Bestätigungslink in der Mail, lässt sie sich auch mit selbst geschriebener Textfassung nicht übernehmen.
- Am Handy bleibt das angetippte Teil über den Einstellungen sichtbar. Am Rechner ist die Mail breiter.
- Ein neu hochgeladenes Bild ist gleich ausgewählt, ohne zweites Fenster.
- Platzhalter stehen mit Namen statt mit Codes da.
- Am Handy steht bei der gesperrten „KI-Hilfe“ wieder ihr Name neben dem Schloss.
- Ein Klick auf eine einzeilige Zeile wählt sie aus, statt „Baustein einfügen“ zu öffnen.

### Behoben: Senden
- Ging eine Test-Mail nicht raus, zeigt der Entwurf beim Wiederkommen nicht mehr „Geschickt an …“. Der Code einer früher
  angekommenen Test-Mail gilt weiter.
- Ein falscher Code wird direkt am Feld gemeldet.
- Verwaltung, Test-Mail und Meldungen sagen durchgehend „Senden“ und „Code“.

### Behoben
- Newsletter wechseln direkt nach dem Tippen in einem Entwurf: Der Text wird erst gespeichert. Gelingt das nicht, fragt
  die Seite einmal, und wer bleibt, behält Entwurf, Eingabe und Newsletter.
- „Mails an Leser“ am Rechner: Beim Rollen der Seite verdeckt die Werkzeugleiste die Einstellungen eines Bausteins nicht
  mehr.

### Verbessert: Seiten der Verwaltung auf Handy, Tablet und Rechner
- Jede Seite hat nur noch einen hervorgehobenen Knopf.
- In den Dialogen der Formulare bleiben die Knöpfe sichtbar; am Handy steht „Löschen“ abgesetzt.
- „Versände vergleichen“ zeigt jeden Versand einmal, mit ganzem Namen, auch am Handy.
- „Aussehen der Verwaltung“ sagt, wenn es nicht laden kann, und bietet „Erneut versuchen“ statt eines leeren Formulars.
- Textlinks lassen sich mit dem Finger leichter treffen; die Anmeldeseite hat keine winzige Schrift mehr.
- Lädt eine Detailseite nicht, bleibt ihre Überschrift stehen. Eine leere Empfängerliste nennt den nächsten Schritt.
- Ohne Entwürfe steht der Hinweis auf „Versände“ nur noch einmal da.

## [1.2.0] – 2026-12-30

### Neu: HTML der Anmeldeformulare selbst bearbeiten
- Unter „Formulare“ ändern Sie die HTML-Vorlage für alle Formulare oder geben einem Formular eigenes HTML. Die Vorschau
  daneben zeigt es für Handy und Rechner, leer, mit Fehler und gesendet, auf Wunsch mit dem Aussehen Ihrer Website.
- Was Sie tippen, wird als Entwurf gespeichert. Erst „Veröffentlichen“ ändert die Website, dann sofort und ohne den Code
  neu einzufügen. Frühere Versionen lassen sich zurückholen.
- Dafür bekommt die Website einmal den neuen, zweizeiligen Code („Felder aus dem Newslettersystem“). Überschrift, Knopftext
  und Einwilligungstext tragen Sie dann am Formular ein. Bestehende Formulare und ihr Code bleiben, wie sie sind.
- Eigenes Recht „Formular-HTML bearbeiten“. Beim Update bekommt es, wer Rollen verwalten darf.
- Der KI-Assistent kann dasselbe und veröffentlicht nur nach Rückfrage.
- Skripte, eingebettete Seiten und fremde Ziele lehnt der Server ab.

### Verbessert: Formular ohne Skript
- Lädt das Skript eines Formulars nicht, sehen Leser nach dem Absenden einen verständlichen Text statt technischer Zeichen.

### Fehler behoben: Entwurf verlassen, während das Speichern scheitert
- Wer einen Entwurf verlässt, während das Speichern scheitert oder hängt, erfährt es auf der nächsten Seite und kommt
  mit „Zurück zum Entwurf“ zum eingegebenen Text zurück. „Abmelden“ speichert vorher zu Ende. Vor Abmelden,
  Newsletter-Wechsel und dem Schließen des Tabs kommt dann eine Rückfrage.

### Fehler behoben: Häkchen, Fassungen und Suchfeld
- Das Suchfeld unter „Empfänger“ bleibt auch mit gesetztem Filter breit genug für eine Adresse.
- Brechen Sie die Bestätigung beim Ändern einer Rolle ab, zeigt das Häkchen wieder, was gespeichert ist.
- Lange Betreffe unter „Frühere Fassungen“ sind auf dem Handy nicht mehr am Rand abgeschnitten.

### Schreiben, prüfen, senden: nur der nächste Schritt
- Die Übersicht führt mit „Weiterschreiben“ oder „Neuen Newsletter schreiben“; Zahlen und Verlauf klappt man auf.
- Im Entwurf steht zuerst die Mail. Vor der Test-Mail gibt es nur „Test-Mail an mich“, danach Code und „Senden“.
- Selten Gebrauchtes (andere Ansichten, Vollbild, KI-Hilfe, Fassungen) steht unter „⋯“, Bausteine unter „+ Baustein“.
- Die Vorschau im Entwurf nutzt am Rechner die ganze Höhe des Fensters.
- Entwürfe haken Sie nach „Auswählen“ an. Statt „versenden“ und „freigeben“ heißt es „senden“.

### Domains & Website: DNS-Einträge je Domain
- Je Domain steht eine Karte mit den nötigen DNS-Einträgen zum Kopieren und dem Stand je Eintrag (gefunden, fehlt,
  falsch, nicht geprüft). „Jetzt prüfen“ fragt sofort, zusätzlich prüft das System jeden Tag von selbst.
- Die Liste der Einträge steht nur noch hier. Unter „Absender“ bleiben der Stand (in Ordnung, fehlt, falsch, nicht
  geprüft) und ein Link direkt zur Karte der Domain.
- „Domain hinzufügen“ bereitet eine Domain vor. Entfernen geht nur, solange nichts sie nutzt.
- Auf der Karte einer neuen Domain steht der nächste Schritt („Absender anlegen“) mit Knopf.
- „Einträge kopieren“ gibt die offenen DNS-Einträge als fertigen Text zum Weitergeben aus. Jede Zeile nennt ihren Zweck
  (SPF, DKIM, DMARC, MX). Ohne Antwort des Namensdienstes wird kein Wert angeboten, der einen vorhandenen Eintrag
  ersetzen könnte.
- Fehlt bei einer genutzten Domain ein Eintrag, steht das mit ihrem Namen auch in der Übersicht. Der Assistent kann dasselbe.
- Gibt der Namensdienst keine verlässliche Antwort, heißt es „nicht geprüft“, nie „in Ordnung“. Das gilt auch für die
  Prüfung unter „Absender“.

### Der Link in der Mail bestätigt sofort
- Wer den Bestätigungs-Link antippt, ist ohne zweiten Klick angemeldet. Die Seite prüft dafür unsichtbar mit der
  Torwache; der Knopf erscheint nur ohne JavaScript oder wenn die Prüfung nicht klappt. Das reine Abrufen der Adresse
  bestätigt niemanden. Gilt für Newsletter-Anmeldung und Tag-Vormerkung, auch auf eigener Domain.
- Grenze der Prüfung: Sie hält Programme auf, die Links nur abrufen oder sich als Automat zu erkennen geben. Ein
  Programm, das sich als Mensch ausgibt oder den Knopf drückt, bestätigt trotzdem.
- Ein zweites Öffnen zeigt „Sie sind schon angemeldet“ statt „Link nicht mehr gültig“.
- Der Nachweis der Einwilligung hält fest, ob nach Sicherheitsprüfung oder per Knopf bestätigt wurde.
- **Eigene Website (PHP):** Damit auch dort ohne Klick bestätigt wird, die PHP-Bibliothek und `newsletter.php` neu
  hochladen. Ohne Update bleibt der Knopf wie bisher.

### Adressen
- Vertippte oder nicht existierende Domains werden beim Eintragen und Ändern einer Adresse erkannt (Anmeldeseite,
  Formulare, Website-Anbindung, Verwaltung, Assistent). Im Zweifel wird die Adresse angenommen. Der Import nennt die
  betroffenen Zeilen im Probelauf und übernimmt sie trotzdem. Der Server fragt dafür seinen DNS-Resolver.

### Fehler behoben: Eintragung über ein Formular mit Tag

- Wer den Tag schon hatte, aber nicht (mehr) im Newsletter war (zum Beispiel als „falsch zugeordnet“ entfernt),
  bekam beim erneuten Eintragen keine Mail. Jetzt kommt die Bestätigungs-Mail wie bei jeder Anmeldung.
- Der Satz am Häkchen eines Formulars mit Tag nennt jetzt den Newsletter. **Schon eingebaute Formulare:** den Code
  neu auf der Website einsetzen.

### Fehler behoben: Mail-Editor fragt nicht mehr ständig nach
- Ein offener Entwurf mit Bausteinen wurde etwa viermal pro Sekunde neu aufgebaut, auch wenn niemand tippte. Jetzt nur
  noch nach einer Änderung. Das entlastet Server und Rechner.

### Fehler behoben: Warnungen wieder rot
- „Änderung noch nicht übernommen“ und „geht gerade nicht raus“ sind wieder rote Schilder mit weißer Schrift. In 1.1.1
  waren sie grau und leicht zu übersehen. „ausgeschaltet“ bleibt grau.
- „Achtung: Mindestens ein Formular läuft ohne Schutz“ unter „Schutz vor Bots“ ist auch in der einfachen Ansicht rot.

### Fehler behoben: Einstellungen luden nicht zu Ende
- Wer unter „Einstellungen“ einen Bereich antippte, während die Seite noch lud, sah dauerhaft nur Platzhalter. Jetzt
  erscheint der Bereich, sobald die Einstellungen da sind.

### Mails an Leser: „Gestalten“ zeigt Logo und Fuß
- Unter „Gestalten“ steht um die Bausteine der feste Rahmen der fertigen Mail: oben das Logo, unten Kontaktdaten,
  Impressum und Datenschutz (bei Mails auch, warum sie kommt), mit denselben Abständen. Das gilt auch für die Seiten.
- Der Rahmen lässt sich nicht bearbeiten; ein Antippen sagt, wo man Logo und Kontaktdaten ändert. Der graue Satz
  „Unten kommen immer dazu …“ ist damit weg. Eigenes HTML bleibt, wie es ist. Bei der Bestätigungs-Mail sind Logo
  und Fuß eigene Bausteine (siehe unten).
- Der Hinweis nach dem Antippen rückt immer ins Bild, auch wenn der Fuß am Handy unter dem Bildrand endet.

### Newsletter-Gruppen: wer Zugriff bekommt
- „Gruppe ändern“ nennt vor dem Speichern, wer dadurch Zugriff auf den Newsletter bekommt oder verliert, mit Rollen.
  Der KI-Assistent nennt dieselben Personen.
- Wer alle Newsletter verwaltet, sieht auf der Seite „Newsletter“ je Zeile die Zahl der Angemeldeten und der Personen
  mit Zugriff.

### Übersicht „Einfach“ mit Kacheln
- Statt Sätzen stehen dort sechs Kacheln: Empfänger, Neu dabei, Noch offen, Abgemeldet, Unzustellbar und Alle
  Adressen, darunter der letzte Versand. Antippen öffnet die Empfängerliste mit genau dieser Zahl.
- Die Empfängerliste hat dafür den Status-Filter „Angemeldet, auch unzustellbar“.

### Fehler behoben: entfernte Personen beim Update
- Wer schon unter einer älteren Fassung den letzten Zugang verloren hat, erscheint beim Update nicht mehr beim ersten
  Newsletter. Die Fassungen 0.29.0 bis 1.1.1 taten das beim Update noch einmalig.
- Wer dort bereits wieder aufgetaucht ist („Keine Rolle – darf nichts“), bleibt in der Liste. „Entfernen“ beim einzigen
  Newsletter sperrt nur den Zugang. Aus der Liste nimmt die Person, wer alle Newsletter verwaltet: auf der Personenseite
  einen anderen Newsletter hinzufügen, dann beim ersten „Entfernen“.
- Ein Rückweg auf 0.28.0 oder älter kann solche Personen weiterhin eintragen: Diese Fassungen tun das beim Start selbst.

### Fehler behoben: Vorlagen im Assistenten bei mehreren Newslettern
- Wer mehrere Newsletter hat, konnte im Assistenten nicht angeben, für welchen eine Vorlage gilt. Die
  Vorlagen-Werkzeuge nehmen den Newsletter jetzt an; erlaubt ist nur, wofür die Person eine Rolle hat.

### Fehler behoben: Logo und Vorschaubild unter „Medien“
- Ein Bild, das als Logo, Symbol oder Vorschaubild für geteilte Links gewählt ist, lässt sich unter „Medien“ wieder
  löschen. Die Nachfrage sagt, wo es verwendet wird und was danach dort steht.
- Die Medienliste und die Seite des Bildes nennen diese Verwendungen statt „Noch nicht verwendet“.
- Im Dialog „Gruppe ändern“ ist „Gruppe“ jetzt als Auswahlfeld erkennbar und am Handy groß genug.

### Bestätigungs-Mail: alles antippen und ändern
- Unter „Gestalten“ ist jedes Teil der Bestätigungs-Mail ein eigener Baustein: Logo, Texte, Knopf, „Warum diese Mail“,
  Kontakt, Impressum und Datenschutz sowie Hintergrund und Breite der Mail. Alles lässt sich ändern, verschieben und
  löschen. Vorschau, Test-Mail und echte Mail sind gleich; die Textfassung folgt.
- Vorhandene Mails sehen nach dem Update aus wie vorher. Ohne Bestätigungslink lässt sich nichts übernehmen; fehlen
  Impressum oder Datenschutz, steht nur ein Hinweis da.
- Gilt für die Bestätigungs-Mail aus Bausteinen. Eigenes HTML und reine Textfassungen bleiben, wie sie sind; die
  anderen Mails an Leser folgen später.

## [1.1.1] – 2026-12-29

### Status überall als Symbol mit Wort
- DNS- und Signatur-Prüfung, Mailserver, Spam-Einschätzung, Versände, Personen und Schutz vor Bots zeigen ihren Status
  mit demselben Symbol und Wort, hell und dunkel. Ein DNS-Hinweis steht auch in der Absender-Liste als Hinweis.
- Beim Laden von DNS-Prüfung, Verbindungs-Prüfung und Übersicht springt nichts mehr.

### Statistiken „Einfach“ oder „Ausführlich“
- Auf der Seite einer Person unter „Personen & Rechte“ wählen Sie „Einfach“ oder „Einfach und ausführlich“. Wer beim
  Update schon da ist, sieht weiter alles; neu angelegte Personen beginnen mit „Einfach“.
- „Einfach“ zeigt auf Übersicht, Versandbericht und „Schutz vor Bots“ wenige Zahlen in ganzen Sätzen, ohne Diagramme,
  Adressen und Einstellungs-Reiter. Wichtige Warnungen bleiben.
- Mit beiden Stufen wechseln Sie oben auf jeder dieser Seiten zwischen „Einfach“ und „Ausführlich“.
- Die Stufe gilt in allen Newslettern, auch für den KI-Assistenten der Person.
- Sind Anmeldungen nicht angekommen, weil sie von einer nicht erlaubten Website kamen, steht das unter „Bitte prüfen“.

### Eingefügte Mails sehen als Bausteine aus wie vorher
- „In Bausteine umwandeln“ übernimmt jetzt Hintergrund, Rahmen, runde Ecken, Abstände, Schrift und Farben, Kästen,
  Spalten und Zeitpläne. Texte und Links bleiben immer erhalten.
- Sieht es noch nicht richtig aus, baut „Mit Claude nachbauen“ die Mail neu. Nur dann geht der Inhalt an Claude;
  übernommen werden nur geprüfte Bausteine.
- Neu im Baukasten: „Aussehen“ bei jedem Baustein, „Aussehen der ganzen Mail“ und der Baustein „Zeitplan“.
- Auch Mails ohne eigene Schrift oder Fläche sehen danach aus wie vorher; Abstände am Handy bleiben.
- Die Fußzeile mit dem Abmeldelink ist auch unter dunklen Mails lesbar.
- Behoben: „Text ändern“ brach ab, wenn ein Textstück mit Ü, Ä, Ö oder „ begann.
### Adressen: Status-Symbole nachgebessert
- Am Handy steht das Symbol links vor der Adresse und liegt nicht mehr auf dem Text daneben. Die Symbole sind etwas
  größer, das Wort erscheint dunkel hinterlegt.

### Personen & Rechte
- Eine Person öffnet man jetzt mit einem Klick (oder mit der Tastatur) auf ihre Kachel; den Knopf „Bearbeiten“ gibt
  es nicht mehr.
- Der Umschalter Personen/Rollen ist nur noch so breit wie seine Einträge. Beim Wechsel gleitet die Markierung zum
  neuen Eintrag, die Seite bleibt stehen.

### Unbestätigte Adressen erneut einladen
- Auf der Seite jeder Adresse, die noch nicht bestätigt ist, steht „Bestätigungs-Mail erneut senden“, auch wenn nie eine
  Mail zurückkam. Bei mehreren Newslettern geht die Mail zu dem, auf den die Adresse wartet; sind es mehrere, wird
  gefragt. Zwischen zwei Mails liegen weiterhin mindestens 15 Minuten.

### Gespeicherte Ansichten auf „Empfänger“
- Wer die Liste gefiltert hat, speichert den Filter unter einem Namen und ruft ihn über „Ansicht“ wieder auf, mit der
  aktuellen Zahl der Empfänger. Eine Ansicht gilt nur für die eigene Person oder für alle dieses Newsletters.
- Umbenennen, neu speichern und löschen: wer die Ansicht angelegt hat; geteilte Ansichten auch, wer den Newsletter
  verwaltet. Der Assistent kann dasselbe mit denselben Rechten.
- Ist gefiltert und noch nicht gespeichert, steht neben der Auswahl „Als Ansicht speichern“. Eine Ansicht zu
  überschreiben fragt vorher nach und lässt sich zurücknehmen.

## [1.1.0] – 2026-12-27

### Adressen: Status als farbiges Symbol
- In der Liste steht statt des Worts ein Symbol in Statusfarbe. Das Wort erscheint beim Überfahren, Antippen und mit
  der Tastatur. Dieselben Symbole stehen im Status-Filter und auf der Seite einer Adresse vor dem Wort.

### Bestätigungs-Mails, die nicht ankommen
- Kommt eine Bestätigungs-Mail zurück oder lehnt der Mailserver sie sofort ab, steht die Adresse auf „unzustellbar“,
  mit dem Grund in einfachen Worten und dem nächsten Schritt auf ihrer Seite. Liste, Übersicht und KI-Assistent zeigen
  dasselbe. An solche Adressen geht kein Newsletter; gelöscht wird nichts.
- Das gilt für Mails, die nach dem Update verschickt werden. Wartet eine ältere Adresse vergeblich, tragen Sie sie
  unter „Empfänger hinzufügen“ noch einmal ein.

### Seiten: „Text ändern“ direkt in der Seite
- Die Seiten unter „Mails an Leser“ haben jetzt wie die Mails den Reiter „Text ändern“: Titel, Texte, Knöpfe und die
  Wörter des Anmeldeformulars lassen sich direkt in der Seite tippen.

### Anzeige und Lesbarkeit
- Knöpfe, die etwas löschen, sind rot, nicht erst beim Darüberfahren. Erledigte Schritte vor der Freigabe tragen
  einen grünen Haken.
- Nichts mehr ist seitlich abgeschnitten: „Personen & Rechte“ am Handy mit langen Namen, die Tabellen unter „Tags“
  und „Empfänger“ am kleinen Laptop, die Zahlen zu den Schaubildern und die Werkzeugleiste unter „Mails an Leser“
  (dort ohne grauen Kasten).
- Lange Namen, Absender und Adressen stehen ganz da statt mit „…“.
- Safari: Die Seite eines Bildes in „Medien“ mit Abrufen lädt wieder.
- Das Protokoll schreibt bei genau einem Empfänger „1 Sendung“ statt „1 Sendungen“.
- Safari und iPhone: Verkleinerte Mails (Vorschau der Leser-Mails, „Text ändern“, „In Bausteine umwandeln“) füllen
  ihren Rahmen; bisher standen sie dort nur halb so breit.

### Verwaltung am Handy
- Die Leiste am unteren Rand ist weg, sie doppelte das „Menü“ oben. Alle Bereiche stehen wie bisher im Menü; die
  Auswahlleiste sitzt jetzt ganz unten. Am Tablet bleiben die vier Knöpfe oben.

### Neue Lizenz
- Ab dieser Version steht das Newslettersystem unter der AGPLv3 statt MIT. Für Ihren Betrieb ändert sich
  nichts. Wer eine geänderte Fassung anderen anbietet, auch nur über das Netz, muss deren Quelltext mitgeben. Die
  PHP-Bibliothek für Ihre Website bleibt unter MIT.

### PDFs in „Medien“
- Unter „Medien“ laden Sie auch PDFs hoch (Flyer, Aushänge, höchstens 15 MB). Sie bleiben, wie sie sind, und haben
  einen festen Link über Ihre Adresse für E-Mails.
- Im Entwurf verlinken Sie ein PDF im Text- oder Knopf-Baustein. Es hängt nie an der Mail. Dasselbe geht über den
  KI-Assistenten.
- Wer die PHP-Bibliothek auf der eigenen Website nutzt, lädt `newsletter.php` neu, damit PDFs beim Speichern einen
  passenden Dateinamen haben.

### Übersicht anpassen
- Übersicht „Anpassen“: Jede Person verschiebt, vergrößert, entfernt und ergänzt ihre Kacheln selbst, je Newsletter;
  auch über den Assistenten.

### Editor
- Auch unter „Text ändern“ Getipptes bleibt erhalten, wenn man sofort die Seite wechselt. Bisher ging es ohne
  Hinweis verloren; beim angehaltenen Versand und unter „Mails an Leser“ kommt jetzt eine Rückfrage.
- Beim Anlegen oder Anklicken eines Bausteins stehen seine Einstellungen wieder von oben da; bisher war am Rechner
  unter Umständen „Bild wählen“ weggerollt.
- Wer direkt nach dem Tippen die Seite wechselt, verliert die letzte Eingabe nicht mehr, und „Entwürfe“ zeigt gleich den neuen Stand.
- Ist ein gewähltes Bild unter „Medien“ gelöscht worden, lässt sich beim Baustein wieder ein anderes wählen.
- Unter „Mails an Leser“ und bei der Bildbeschreibung in „Medien“ kommt vor dem Verlassen eine Rückfrage,
  wenn Änderungen noch nicht gespeichert sind. Bisher gingen sie ohne Hinweis verloren.
- Beim Wechsel des Newsletters mit ungespeicherten Änderungen kommt nur noch eine Rückfrage statt zwei
  nacheinander.

### Verwaltung: Fehler aus 1.0.0 behoben
- Beim Seitenwechsel liegen alte und neue Seite nicht mehr übereinander, und nichts wird mehr verzerrt. In den
  Einstellungen wechselt nur noch die rechte Spalte.
- Von „Liste ansehen“ geht es mit „Zurück zum Entwurf“ zurück.
- Werkzeugleiste und Auswahlleiste stehen ohne weißen Kasten da; Kopf der Seitenleiste, schmale Seitenleiste und die
  Adresse in „Newsletter bearbeiten“ sind aufgeräumt.
- Haupttasten: weiße Schrift auf dunklerem Orange. Bestandene Prüfschritte haben einen grünen Haken,
  „Änderung noch nicht übernommen“ ist deutlich rot.

### HTML-Stück: Text ändern ohne Code
- Ein Klick auf ein HTML-Stück unter „Gestalten“ sagt jetzt, dass sich Wörter und Links darin unter „Text ändern“
  direkt in der Mail ändern lassen. Die Gestaltung des Stücks bleibt, wie sie war.

### Schutz vor Bots: sehen, woher die Abweisungen kommen
- Tippen Sie unter „Warum abgewiesen“ auf einen Grund: Sie sehen Website, Formular und Schritt. Eine als fremd
  abgewiesene Website können Sie dort nach einer Rückfrage erlauben. Auch der KI-Assistent kann die Zahlen lesen.
- Gezählt wird erst ab diesem Update; ältere Abweisungen gibt es nur als Summe. Gespeichert werden nur der Name der
  Website, das Formular, der Grund und die Zahl je Tag, keine IP-Adressen.
- Damit neue Anmeldungen ihrem Formular zugeordnet werden, kopieren Sie den Code eines Formulars neu auf Ihre Website.
  Alter Code funktioniert weiter und steht als „Formular nicht bekannt“ da.

### Erneut eingetragen: Mail „Sie sind bereits angemeldet“
- Wer schon angemeldet ist und sich über die Anmeldeseite, die eigene Website oder ein Formular ohne Tag erneut
  einträgt, bekommt jetzt die Mail „Sie sind bereits angemeldet“ (höchstens eine je Adresse und 24 Stunden). Die
  Meldung im Formular bleibt für alle gleich.
- Je Newsletter abschaltbar: „Einstellungen“ → „Anmeldung“, im Assistenten `already_subscribed_mail`. Vorgabe an,
  auch für bestehende Newsletter. Formulare mit Tag schicken die Mail wie bisher immer.

### „Text ändern“ unter „Mails an Leser“ am Handy
- Am Handy öffnet „Mails an Leser“ jetzt in Handy-Breite, wie bei Entwürfen: eine eingefügte Mail mit festen Spalten steht
  ganz da und ist rechts nicht mehr abgeschnitten.

### „Text ändern“ zeigt breite Mails ganz
- Eine eingefügte Mail, die breiter ist als der Platz im Editor, wird jetzt auch am Rechner als Ganzes verkleinert
  gezeigt, bei Entwürfen und unter „Mails an Leser“. Bisher war sie rechts abgeschnitten.

## [1.0.0] – 2026-12-25

### Neues Aussehen der ganzen Verwaltung
- Jede Seite sieht neu aus, hell und dunkel, vom Handy bis zum großen Bildschirm: helle Karten auf Grau, eine eigene
  Schrift für Überschriften, Orange nur noch für das Wichtigste. Alle Funktionen sind geblieben.
- Die Übersicht beginnt mit „Neuer Entwurf“. Zwei Diagramme zeigen Empfänger sowie An- und Abmeldungen, die Versände
  vergleichen Sie beim letzten Versand. Läuft gerade ein Versand, steht er oben.
- „Entwürfe“ und „Versände“ zeigen Briefumschläge mit dem ganzen Betreff im Fenster: Ein Entwurf hat noch keine Marke,
  ein verschickter trägt Marke und Poststempel, ein laufender oder angehaltener zeigt den Fortschritt.
- Im Versandbericht und im Entwurf stehen die wichtigsten Zahlen groß.
- Auch die Anmelde- und Einrichtungsseiten der Verwaltung und „Assistent verbinden“ sehen so aus.
- Haben Sie unter „Aussehen der Verwaltung“ eine eigene Farbe oder ein eigenes Logo gewählt, gelten sie weiter. Die
  Akzentfarbe eines Newsletters färbt die Seiten und Mails seiner Leser, nicht die Verwaltung.
- Logo und Symbol unter „Aussehen der Verwaltung“ wählen Sie wie überall aus „Medien“ oder laden sie dort im Dialog
  hoch. Gespeichert wird eine eigene Kopie: Sie bleibt, wenn das Bild unter „Medien“ gelöscht wird. Auch der
  KI-Assistent kann ein Bild aus „Medien“ angeben.
- Leere Kästchen zum Ankreuzen sind deutlicher umrandet, gesperrte Auswahlknöpfe schrumpfen nicht mehr auf einen Punkt.
- Am Handy und am Tablet beginnt „Neuer Entwurf“ mit dem Schreiben; die Empfänger öffnen Sie über „Empfänger wählen“.

### Behoben
- Auf der Übersicht steht ein geplanter Versand als „Nächster Versand“. „Letzter Versand“ nennt, was wirklich
  hinausgegangen ist oder gerade hinausgeht.
- Im Protokoll steht bei einem vorhandenen Bild sein Dateiname statt „Bild (gelöscht)“.
- Die Vorschau unter „Aussehen der Verwaltung“ zeigt die Anmeldung so, wie sie aussieht.
- Ein breites eigenes Logo der Verwaltung wird auf der Anmeldeseite und im Menü nicht mehr gestaucht.

### Update von älteren Ständen
- Das Update von 0.22.0 oder älter bricht nicht mehr ab, wenn sich die Namen zweier Rechtegruppen verschiedener
  Newsletter nur in Akzenten, „ß“/„ss“ oder einem Leerzeichen am Ende unterscheiden („Büro“ und „Buro“). Die Rechte
  bleiben je Person gleich.
- Das Update von 0.20.0 oder älter wird nicht mehr wegen Personen abgelehnt, die sich über ein Formular mit Tag
  angemeldet und bestätigt haben. Die Vorprüfung nannte sie „nur vorgemerkt“ und riet, sie zu löschen; das Update
  macht sie zu Abonnenten.

### „Text ändern“ auch für eingefügtes HTML unter „Mails an Leser“
- Eine eingefügte Mail an Leser lässt sich jetzt wie ein Entwurf direkt in der Mail ändern: in den Text klicken und
  tippen. Die Textfassung zieht mit, Gestaltung und Knöpfe bleiben.

### Domains & Website
- Neuer Menüpunkt „Domains & Website“: Hier stehen „Adresse in E-Mails“ und „Anmeldung über die eigene Website“.
  Beides ist aus „Einstellungen“ → „Anmeldung“ umgezogen; dort bleibt ein Satz mit Link. Sichtbar für Personen, die
  den Newsletter verwalten.
- Assistent: Die Adresse in E-Mails ändert jetzt das Werkzeug `link_address_set`; `newsletter_settings_save` nimmt
  `link_mode`, `link_host` und `link_url` nicht mehr an und sagt das.
- Das Menü zeigt die markierte Seite auch in kleinen Fenstern, und eine feine Linie zeigt, dass es weitergeht.

### Assistent: klare Antwort beim Abmelden
- Nach dem Abmelden sagt der Assistent, wer von welchem Newsletter abgemeldet wurde und dass die Person ihn nicht mehr
  bekommt. Vorher stand dort nur der Name des Newsletters.
- Wird der Newsletter als „falsch zugeordnet“ entfernt, sagt die Antwort auch das.
- Fehlt der Grund fürs Entfernen, sagt er das auch dann, wenn jemand nur abmelden darf (vorher: „Dafür fehlt dir das
  Recht.“). Die Rechte selbst sind unverändert.

### Die Nummer 1.0.0
- Mit diesem Release trägt das Newslettersystem die Nummer 1.0.0. Formulare, Links, Mails und Einstellungen laufen nach dem Update
  unverändert weiter; `newsletter --version` und die Statusabfrage nennen die neue Nummer.

## [0.29.0] – 2026-12-24

### Hinweis-Kasten und Meldungen der Anmeldeseite
- Der „Hinweis-Kasten“ ist auf den Seiten für Leser jetzt ein Kasten mit farbigem Rand, wie im Editor.
- Fehlt beim Anmeldeformular ein Pflichttext, steht die Meldung in richtigem Deutsch direkt am markierten Feld.

### Schutz vor Bots: schwerere Aufgaben und Konsolen-Ausgabe
- Im Überblick steht je Eingang mit Torwache, wie oft in den letzten 30 Tagen jemand eine schwerere Aufgabe bekam.
  Gezählt wird ab dem Update.
- Neuer Schalter „Schritte in der Browser-Konsole zeigen“ (Reiter „Formulare und Seiten“, „Fehlersuche“) und
  `debug_console` im Assistenten: solange er an ist, steht jeder Schritt der Torwache in der Konsole der Seite, sonst
  nichts.

### Fehler behoben: entfernte Personen und SPF-Eintrag
- Wer den letzten Zugang verliert (Gruppenrolle entzogen, Gruppe gelöscht, oder aus dem einzigen Newsletter entfernt),
  erscheint nach einem Neustart nicht mehr beim ersten Newsletter. Wer dort schon wieder aufgetaucht ist, bleibt dort.
- Ein SPF-Eintrag mit „+ALL“ in Großschreibung gilt nicht mehr als in Ordnung; der Wert zum Kopieren ersetzt ihn.

### Einstellungen in Kategorien und eigenes Branding
- „Einstellungen“ ist in Kategorien gegliedert: Branding, Anmeldung, Versand, Kontakt und Rechtliches, Zuweisen. Links
  die Liste, rechts nur die gewählte; auf dem Handy eine Liste mit Unterseiten. Ein Suchfeld findet jede Einstellung,
  jede Kategorie speichert für sich und sagt, wenn etwas noch nicht gespeichert ist. Alte Links funktionieren weiter.
- Je Newsletter: eigenes Logo für dunklen Hintergrund und die Schrift (Standard, Georgia, Verdana), zusätzlich zu Logo
  und Akzentfarbe, mit Vorschau von Anmeldeseite und Mail vor dem Speichern und „Auf Standard zurücksetzen“.
- Für die ganze Installation (nur Verwaltung aller Newsletter): Name, Logo, Symbol und Farbe der Verwaltung samt
  Anmeldeseite und App-Symbol. Alles auch über den Assistenten-Zugang.
- Bilder werden direkt am Feld gewählt oder hochgeladen, auch das Symbol; es wird mit „Speichern“ übernommen.
  Entfernen und Zurücksetzen fragen vorher nach, und vor dem Neuladen wird an Ungespeichertes erinnert.
- In der Bildauswahl („Bild wählen“) sind auch breite Bilder wie Logos ganz zu sehen statt abgeschnitten.
- Bestehende Einstellungen bleiben beim Update, wie sie sind.

### Anmeldeseite wie die anderen Leserseiten bearbeiten
- Die Anmeldeseite steht unter „Mails an Leser“ im selben Editor: Entwurf, Vorschau, Veröffentlichen, frühere Fassungen
  und Zurück auf Standard, auch über den Assistenten.
- Texte, Bilder und Bausteine über und unter dem Formular. Das Formular ist ein fester Baustein: verschiebbar, nicht
  löschbar; Beschriftung, Platzhalter, Knopf und der Satz neben dem Häkchen sind änderbar. Der Hinweis zur Abmeldung
  bleibt. Der Nachweis speichert den Satz, den die Person gesehen hat.
- Die Textfelder in den Einstellungen entfallen; vorhandene Überschrift, Einleitung und Knopfbeschriftung werden beim
  Update übernommen.
- Ohne eigenen Absendernamen steht kein „Newsletter von Newsletter“ und keine doppelte Überschrift mehr da.
- Bilder aus „Medien“ werden jetzt auch auf den Leserseiten angezeigt.

### Eigenes Symbol je Newsletter auf den Seiten für Leser
- **Einstellungen → „Symbol“**: Bild hochladen oder aus den Medien wählen; es erscheint im Browser-Tab und auf dem
  Home-Bildschirm, auf jeder eigenen Domain auch unter `/favicon.ico`. Auch der Assistent kann es setzen
  (`symbol_media_id`).
- Ohne eigenes Bild steht dort der Anfangsbuchstabe des Absendernamens auf der Akzentfarbe, nie das Zeichen der
  Verwaltung.

## [0.28.0] – 2026-12-24

### Vorschau beim Teilen von Links
- Unter „Einstellungen“ lassen sich Titel, Beschreibung und Bild festlegen, die Messenger und soziale Netze zeigen, wenn
  jemand die Anmeldeseite verschickt, mit Vorschau. Auch über den Assistenten.
- Ohne eigene Angaben erscheinen Name und Logo des Newsletters. Seiten hinter persönlichen Links zeigen nur diese.

### Anmeldung, Abmeldung und Nachweis
- Die Empfängerseite und der Assistent zeigen bei mehreren Newslettern jede Anmeldung einzeln, mit Status, Verlauf und
  dem Text, dem die Person zugestimmt hat.
- Wer sich nach einer Abmeldung neu anmeldet, behält den früheren Nachweis: Er steht weiter im Verlauf und in der
  Nachweis-Datei.
- Der gespeicherte Einwilligungstext ist der, der beim Anmelden gezeigt wurde, auch wenn er danach geändert wird.
- Eine Bestätigungs-Mail, die nicht rausging, wird später noch einmal versucht.
- Für stillgelegte Kunden bestätigt auch der Link über die Website nichts mehr.
- Gesperrte Adressen werden bei einer erneuten Anmeldung nicht wieder gespeichert.

### Rechte
- Wer in der Verwaltung abmelden darf, darf das jetzt auch über den Assistenten.
- Wird das Speichern einer Rolle abgelehnt, bleiben auch ihre Rechte unverändert.

### Update und Rückweg
- Ein alter Mailserver lässt sich nach dem Update löschen, sobald kein Absender mehr darüber sendet.
- Nach einem Rückweg auf eine ältere Version wirkt die dort getroffene Wahl des Mailservers.
- Wer aus einem Newsletter entfernt wurde und nur über eine Newsletter-Gruppe Zugang hat, taucht nach einem Neustart
  nicht mehr beim ersten Newsletter auf.

### Rückfrage, bevor Text verloren geht
- Die Rückfrage kommt jetzt auch bei der Zurück- und Vorwärts-Taste des Browsers, bei „Abmelden“ und beim Wechsel des
  Newsletters im Menü.

### Versand und Absender: kleinere Fehler behoben
- Jede Mail wird mit der Uhrzeit festgehalten, zu der sie rausging (nicht mit dem Beginn des Durchgangs). Die Grenzen je
  Minute und Stunde halten damit auch bei langen Durchgängen.
- Wer während der letzten Mail anhält, findet den Versand trotzdem abgeschlossen, mit Rückmeldung.
- Gescheiterte Adressen, die danach gelöscht wurden, zählen im Bericht weiter mit; die Seite nennt ihre Zahl.
- Ein geänderter DKIM-Selector oder Server-Name setzt die DNS-Anzeige auf „noch nicht geprüft“.
- Der vorgeschlagene SPF-Eintrag endet auf „~all“, auch wenn der vorhandene jedem das Senden erlaubt.
- Wird das Anlegen eines Mailservers wegen des Absenders abgelehnt, bleibt kein halber Server zurück.
- Wird der ausgewählte Absender zum Standard, zeigt die Auswahl „Standard“ statt nichts, und der Newsletter folgt ihm.

### Absender mit Umlaut-Domain werden gültig unterschrieben
- Bei Absendern wie `post@prüfung.example.test` war die eigene Unterschrift bisher bei keinem Empfänger gültig. Jetzt
  geht die Domain in ihrer technischen Schreibweise (`xn--…`) raus; in der Verwaltung bleibt sie wie eingegeben.

### Verlauf eines Empfängers
- Lässt sich die Bestätigungs-Mail beim Hinzufügen oder Ändern einer Adresse nicht verschicken, sagt das die
  Verwaltung, und im Verlauf steht nicht mehr „Bestätigungs-Mail verschickt“.
- Greift die Sperrfrist, sprechen Verlauf und Meldung von Versuchen statt von verschickten Mails. Nach „Adresse ändern“
  bei einer unbestätigten Adresse nennt die Fehlermeldung die mögliche Wartezeit von 15 Minuten.

### Newsletter zur Wunschzeit versenden
- **„Jetzt“ oder „Am … um … Uhr“** beim Freigeben. Der geplante Newsletter geht zur gewählten Zeit (deutsche Zeit) von
  selbst raus; bis dahin lassen sich auf seiner Seite die Zeit ändern oder die Planung abbrechen (dann liegt er wieder in
  den Entwürfen). War der Server zur Wunschzeit aus, geht er raus, sobald der Server wieder läuft.
- **Im Assistenten:** `freigeben` mit `send_at`, dazu `send_reschedule` und `send_cancel`.
- **Rückweg:** Eine ältere Version verschickt Geplantes weiter zur gewählten Zeit, zeigt die Zeit aber nicht an.

### Turnstile
- README, Deploy-Anleitung und die Hilfe im Einrichtungsskript nennen Site Key und Secret Key wie Cloudflare und
  verweisen auf das Formular statt auf die Einstellungen.

### Schutz vor Bots

- Eine öffentliche Liste, die sich nicht laden lässt, sagt das auf der Seite; „kein Schutz“ heißt überall „ohne Schutz“;
  ohne Änderungsrecht sehen die Auswahlfelder gesperrt aus.
- Neue Seite „Schutz vor Bots“: je Eingang, wie er geschützt ist, was angenommen und warum abgewiesen wurde. Die Karte
  dazu in den Einstellungen entfällt.
- Jedes Formular hat genau einen Schutz (keinen, Torwache oder Cloudflare Turnstile). Die bisherige Wahl wird beim
  Update übernommen.
- Empfindlichkeit je Eingang und Ausnahmen für IP-Adressen.
- Eigene Sperrliste für IP-Adressen und öffentliche Listen (Tor, Spamhaus DROP, Rechenzentren; in der Vorgabe aus, sie
  machen nur die Aufgabe schwerer und werden täglich geladen).
- Die Meldung „Sicherheitsprüfung abgeschlossen.“ lässt sich jetzt auch auf der Seite ein- und ausblenden.
- Fehlermeldungen stehen direkt am Feld.
- Anmeldungen über Formulare ohne Schutz stehen als eigener Eingang „Formulare ohne Schutz“ in der Übersicht.
- **Rückweg:** Eine ältere Version schützt Formulare wieder nach den alten Schaltern; Empfindlichkeit, Ausnahmen,
  Sperrliste und öffentliche Listen gelten dort nicht.

### Anmeldeschutz weist niemanden mehr wegen der Menge ab
- Kommen viele Anmeldungen von derselben Adresse (Mobilfunk, Büro), wird die Prüfung im Browser nur aufwendiger;
  bisher wurde ab 128 Aufgaben in 5 Minuten abgewiesen.

### Geändert
- Den Newsletter wechseln Sie nur noch über die Auswahl in der Seitenleiste. Der Knopf „Wechseln“ auf der Seite
  „Newsletter“ entfällt; „gerade gewählt“ zeigt weiter, wo Sie sind.

### Behoben
- Ein neues Release erscheint erst, wenn sein Abbild fertig ist. Fehlt es trotzdem, sagt `update.sh`
  „Version X wird noch gebaut, bitte später erneut“ und ändert nichts. Bei der Erstinstallation prüft
  `setup.sh` das, bevor es etwas anlegt; später denselben Befehl erneut ausführen.

## [0.27.0] – 2026-12-23

### Formular-Code: Datenschutz-Link und Fehlermeldungen an einer Stelle
- **Wichtig: Den Code einmal neu einsetzen.** Schon eingebaute Formulare bleiben, wie sie sind, bis Sie unter
  „Formulare“ den Code neu kopieren und auf Ihrer Website ersetzen.
- Unter der Einwilligung steht jetzt ein Link „Datenschutzerklärung“. Jedes Formular kann eine eigene Adresse haben
  (ganze Adresse mit `https://` oder ein Anker auf derselben Seite wie `#datenschutz`); ohne eigene gilt die aus den
  Einstellungen. Ist nirgends eine eingetragen, hat der Code keinen Link; Verwaltung und Assistent weisen darauf hin.
- Bei Fehlern steht genau eine deutsche Meldung unter dem Knopf, nicht mehr zusätzlich eine Sprechblase des Browsers.
  Das gilt auch für die eigene Anmelde- und Abmeldeseite.
- Lädt die Sicherheitsprüfung nicht, steht statt „Einen Moment …“ eine verständliche Meldung da.
- **Vor dem Update wissen:** Neue Spalte in der Datenbank (Migration 0081).

### Verbindungstest ohne Absender
- „Verbindung testen“ an einem Mailserver, den noch kein Absender nutzt, meldet keine abgelehnte Absenderadresse mehr:
  Die Verbindung gilt als in Ordnung, der letzte Schritt verweist auf „Absender“ (Oberfläche und Assistent).
- Beim Absender steht die Anleitung zum Eintragen der DNS-Einträge nur noch, solange etwas fehlt.

### Rückläufer in der Verwaltung
- Unter „Mailserver“ lässt sich das Postfach eintragen, in dem Unzustellbar-Meldungen ankommen („Rückläufer abholen“,
  IMAP). Es wird nur gelesen. Betroffene Empfänger stehen im Bericht des Versands unter „Nicht zustellbar“, mit Grund.
- **Fremde Absender-Domain:** Steht der DKIM-Schlüssel des Programms bei der Domain, geht die Rückadresse an das
  Postfach des Mailservers, und ein SPF-Eintrag ist nicht nötig. Die Absenderadresse, die Leser sehen, bleibt.
- **Rückweg:** Eine ältere Version liest keine Rückläufer und zeigt die so gemeldeten Empfänger wieder als zugestellt.

### Entwurf: Spam-Einschätzung bleibt auffindbar
- Wer weiter unten in der Spalte „Versand“ die Textfassung ändert, sieht oben eine Zeile „Spam-Einschätzung oben“ samt
  Ergebnis; ein Klick blättert hin.

### Menü in Gruppen
- Die Einträge stehen jetzt unter „Adressen“ (Empfänger, Tags, Formulare, Import), „E-Mails“ (Entwürfe, Versände,
  Vorlagen, Medien, Mails an Leser) und „Verwaltung“; „Übersicht“ steht allein oben. Einige Einträge haben dadurch einen
  neuen Platz. Wer in einer Gruppe nichts sehen darf, sieht auch deren Überschrift nicht.

### Entwurf: Spam-Einschätzung ganz zu sehen
- Die Spam-Einschätzung steht in der Spalte „Versand“ jetzt ganz oben, ihre Warnungen sind auch am Laptop ohne Scrollen
  zu lesen. Geht die Spalte weiter unten weiter, steht dort „Mehr darunter“; ein Klick blättert hin.

### Adresse der Anmeldeseite ändern
- **Kurzname selbst festlegen.** Auf der Seite „Newsletter“ heißt „Umbenennen“ für Personen, die alles verwalten dürfen,
  jetzt „Bearbeiten“: Name und Kurzname in der Adresse (`/c/<kurzname>/subscribe`), auch beim Anlegen. Im Assistenten
  `newsletter_address_set`.
- **Frühere Adressen gelten weiter**, auch in verschickten Mails und für die Ein-Klick-Abmeldung. Kein anderer Newsletter
  kann sie bekommen.
- **Behoben:** Bei Anbindung über die eigene Website zeigte „Anmeldeseite“ auf eine Seite, die es dort nicht gibt.
- **Rückweg:** Eine ältere Version kennt frühere Kurznamen nicht; wurde ein Kurzname geändert, gehen Links mit dem alten
  nach einem Rückweg ins Leere.

### Versandbericht: von der Adresse direkt zum Empfänger
- Unter „Nicht zustellbar“ führt jede Adresse auf die Seite dieses Empfängers. Wer keine Empfänger sehen darf, sieht sie
  wie bisher als Text.

### Der Assistent trägt Adressen ein und ändert sie
- **„Trag bitte … ein“ und „… hat eine neue Adresse“** gehen jetzt im Chat (`contact_add`, `contact_change_address`),
  mit denselben Rechten wie in der Verwaltung und immer mit Bestätigungs-Mail.

### Prüfen, ob die eigene Unterschrift ankommt
- **Test-Mail und Probe unter „Absender“:** Bei Absendern, für die das Newslettersystem selbst unterschreibt, schickt die
  Seite eine Test-Mail an Sie. Geben Sie die angekommene Mail („Original anzeigen“) zurück, und Sie sehen in einfachen
  Worten, ob die Unterschrift gültig ist. Für den Assistenten: `sender_test` und `sender_signature_check`.

### Unterschrift mit eigenem DKIM-Schlüssel
- Behoben: Mails mit eigenem DKIM-Schlüssel hatten beim Empfänger eine ungültige Unterschrift („body hash did not
  verify“), sobald eine Zeile im Mailtext eingerückt war (gestaltete Mails, Bilder in der Mail).

### Kürzere `.env`-Vorlage
- `NEWSLETTER_BACKUP_KEEP` steht nicht mehr in `.env.example`. Es bleiben weiter 14 Sicherungen, vorhandene Einträge in
  `.env` gelten weiter, ändern mit `settings.sh --set`.

### KI-Hilfe: neue Modelle
- Unter „Server“ stehen **Claude Sonnet 5.6** (Standard), **Opus 5.6** und **Haiku 5.5** zur Wahl. Wer 5.5 gewählt
  hatte, nutzt ohne Zutun den Nachfolger 5.6.

### „Text ändern“ auch in Mails aus Bausteinen
- **Tippfehler direkt in der Mail verbessern:** Überschrift, Text, Knopf-Beschriftung und Link-Adressen lassen sich in
  Entwürfen und „Mails an Leser“ in der Mail ändern. Die Änderung steht im Baustein; fett, kursiv, Links und Listen
  bleiben.
- Behoben: Wer unmittelbar nach dem Tippen die Art wechselte, verlor die letzte Eingabe.
- Behoben: Ein Doppelklick auf Knopf oder Link traf eine andere Stelle der Mail; das Feld für die Adresse liegt jetzt
  unter dem Link über der Mail.
- Eine abgelehnte Eingabe gilt als nicht gespeichert: Test-Mail, Freigabe und Übernehmen warten, und vor einem Wechsel,
  der die Eingaben verwerfen würde, fragt die Seite nach.
- Platzhalter stehen auch in „Text ändern“ mit Namen da, und die Mail passt in die Breite.

### Aus Kunden werden Newsletter, Restteile
- Gruppen von Adressen heißen überall „Adressgruppe“; „Gruppe“ meint nur noch die Newsletter-Gruppe.
- **Ein Tag hat keinen Schalter „Bestätigungs-Mail“ mehr.** Das legen die Newsletter-Anmeldung und jedes Formular fest.
  Formulare ohne eigene Einstellung übernehmen beim Update die ihres Tags. Ältere Kopien der PHP-Bibliothek, die noch
  `preregister` aufrufen, bekommen für neue Adressen jetzt immer eine Bestätigungs-Mail.
- **`preregister` ist aus der PHP-Bibliothek entfernt.** Eine Eintragung mit Tag läuft über ein Formular (`submitForm`).

### Außerdem behoben
- **Seiten der Verwaltung blieben manchmal im Ladezustand hängen.** Wurde eine ladende Seite abgebrochen (neu laden, Tab
  schließen, Newsletter wechseln), konnte der Server eine Datenbankverbindung verlieren; nach einigen davon lud keine
  Seite mehr, bis das Programm neu gestartet wurde.
- Kommt trotzdem einmal keine Antwort, steht nach spätestens 20 Sekunden eine Meldung mit „Erneut versuchen“ da.
- Schnelles Hin und Zurück zwischen zwei Seiten zeigt immer die Seite, deren Adresse oben steht.
- „Mails an Leser“: Der Reiter „Text“ der Vorschau zeigt wieder die selbst geschriebene Textfassung, so wie sie rausgeht.

### Entwicklung
- Testläufe lassen keine Test-Datenbanken, Testserver und Arbeitsordner mehr zurück, auch nicht nach einem Abbruch.
  Am Programm im Betrieb ändert sich nichts.

## [0.26.3] – 2026-12-23

### Behoben
- **Assistent, Absender ändern:** Wer nur den Namen änderte, verlor die eigene Unterschrift samt Schlüssel und die
  Antwort-Adresse. Jetzt bleibt alles, was nicht genannt wird. War das schon passiert: den Absender öffnen, wieder
  „Newslettersystem signiert selbst“ wählen und den neuen DNS-Eintrag beim Domain-Anbieter eintragen.
- **Freigegebene Versände** gehen mit der Unterschrift ihres Absenders raus, auch wenn danach der Absender gewechselt
  oder auf einen anderen Mailserver gezogen wird.
- **Neuer Standard-Absender:** Entwürfe, die ihm folgen, brauchen eine neue Test-Mail.
- **Mailserver antwortet nicht:** Der Versand bleibt nicht mehr stehen. Nach zwei Minuten ohne Antwort gilt die eine
  Mail als „unklar“ (nicht noch einmal geschickt), die übrigen über diesen Mailserver warten 15 Minuten; andere
  Mailserver senden weiter.
- **Falsches Passwort beim Mailserver:** Der Versand wartet, statt alle Empfänger als gescheitert zu führen. Nach dem
  Eintragen des richtigen Passworts läuft er weiter.
- **Assistent, genannter Newsletter:** Gibt es ihn für die Person nicht, wird abgelehnt. Vorher wurde still im einzigen
  erlaubten Newsletter gelöscht oder geändert.
- **Wechsel des Verschlüsselungsschlüssels** erfasst jetzt auch die Schlüssel der Absender und den Claude-Schlüssel.
  War er schon gewechselt: Claude-Schlüssel neu eintragen und bei Absendern mit eigener Unterschrift den Absender
  einmal auf „Mail-Anbieter“ und zurück stellen (neuer DNS-Eintrag).
- **Formular mit Tag ohne Bestätigungs-Mail:** Abgemeldete und noch nicht Bestätigte bekommen jetzt die
  Bestätigungs-Mail, statt nur „Danke“ zu lesen.

### Vor dem Update wissen
- Keine neue Migration, die Datenbank wird nicht umgestellt.

## [0.26.2] – 2026-12-23

### Aufräumen alter `.env`-Zeilen: Texte
- Die Prüfansicht sagt je Zeile richtig, ob sie auskommentiert oder gelöscht wird.
- Wo kein Ausrollen nötig ist (alte Zeilen, Release-Kanal), verlangt das Menü keines mehr.
- Nach dem Beenden des Menüs stehen keine `unbound variable`-Meldungen mehr im Terminal.
- Die Frage in `update.sh` nennt vorher, dass Zeilen mit Passwörtern oder Schlüsseln gelöscht werden.

## [0.26.1] – 2026-12-23

### Neu
- Nichts Neues in der Bedienung: ein Reparatur-Release.

### Verbessert
- `update.sh` sagt dazu: „git pull ist nicht nötig, update.sh holt alles selbst.“

### Behoben
- **Eigener DKIM-Schlüssel:** Mails hatten beim Empfänger eine ungültige Unterschrift („body hash did not verify“),
  sobald eine Zeile im Mailtext eingerückt war (gestaltete Mails, Bilder in der Mail).
- **Eigener DKIM-Schlüssel:** Wurde ein Absender geändert (Name, Adresse oder Antwortadresse), gingen seine Mails
  danach ohne Unterschrift raus, obwohl die DNS-Prüfung grün blieb. Das Update repariert betroffene Absender selbst;
  am DNS ist nichts zu ändern. Fehlt einer Unterschrift etwas,
  geht keine Mail mehr ohne sie raus: Newsletter warten, und die Test-Mail nennt den Grund. Mails, die direkt auf eine
  Anmeldung im öffentlichen Formular folgen (zum Beispiel die Bestätigungs-Mail), werden dann nicht verschickt und auch
  nicht nachgeholt; das steht nur im Protokoll des Servers. Nach der Reparatur muss sich die Person erneut anmelden.
- **`git pull` im Release-Stand** brach mit „divergent branches“ ab. Er bleibt unnötig.

## [0.26.0] – 2026-12-22

### Bedienbarkeit (HIG-Prüfung)
- Auf Handy und Tablet sind Knöpfe, Felder und Reiter auf den Seiten mindestens 44 Pixel hoch (Editor, Seitenmenü und
  Dialoge ausgenommen).
- Auf dem Tablet stehen unter „Formulare“ die Knöpfe unter dem Text, „Tags“ zeigt Karten statt Tabelle.
- Scheitert das Laden, steht das jetzt da („Das konnte nicht geladen werden.“); unter „Mein Konto“ bleiben dann keine
  leeren Kästen stehen.
- Ohne Empfänger steht „Noch keine Empfänger.“; lange Adressen brechen vor dem @ um, Betreffs in der Entwurfsliste und auf den Vorlagen
  werden auf dem Handy ganz gezeigt (Vorlagen auch am Tablet und Rechner), das Protokoll zeigt keine Kürzel wie „S(“ mehr.

### Gestaltete Verwaltungsmails (Anfang)
- **Einladung und Versandbericht** kommen als gestaltete Mail mit Knopf, zusätzlich wie bisher als Text. Der Bericht
  führt mit „Bericht ansehen“ direkt zum Versand im richtigen Newsletter.

### Editor
- „Frühere Fassungen“ → „Vergleich“ nennt Bilder beim Dateinamen statt mit internen Adressen.
- „Speichern“ antwortet: Der Knopf zeigt kurz „Fassung gesichert“.

### Alte Zeilen in der `.env`
- **`settings.sh` sperrt das Speichern nicht mehr** wegen Zeilen, die eine frühere Version gebraucht hat. Sie gelten als
  Hinweis („wird nicht mehr gebraucht, steht jetzt in der Verwaltung“), nicht mehr als Tippfehler. Echte Tippfehler
  bleiben Fehler.
- Neuer Menüpunkt **„Alte Zeilen aufräumen“** (ohne Menü: `settings.sh --cleanup`): kommentiert diese Zeilen aus, Zeilen
  mit Passwörtern oder Schlüsseln werden gelöscht; vorher entsteht eine Sicherung. `update.sh` bietet das einmal an.
- `--unset` mit einem abgeschafften Namen, der nicht in der Datei steht, ist kein Fehler mehr.

### Update-Skript
- **Vorabprüfung im Update:** `update.sh` prüft vor dem Umschalten selbst mit der neuen Version, ob die Umstellung der
  Zugriffsrechte möglich ist (auch mit `--dry-run`). Geht sie nicht, ändert sich nichts, die bisherige Version läuft
  weiter, und die Meldung nennt Grund und nächsten Schritt. Von Hand ist nichts auszuführen.
- `update.sh` holt die neuen Betriebsdateien jetzt selbst, hält den Git-Ordner klein und behält lokale Änderungen, die
  dem neuen Stand nicht widersprechen. Installationen von vorher im Kanal `rolling`: einmal `scripts/pull-deploy.sh`.

### Behoben

- „Mails an Leser“: Die Vorschau ist jetzt dieselbe Mail wie Test-Mail und Versand (Logo, Ersatz-Link unter dem Knopf,
  Fuß in der Karte); am Handy wird sie verkleinert statt rechts abgeschnitten. Platzhalter stehen auf der
  Gestaltungsfläche als benannte Marken statt als Codes.

### Editor: Frühere Fassungen
- **„Fassung festhalten“:** So heißt der Knopf eines gespeicherten Entwurfs jetzt (vorher „Gespeichert“).
- **Liste der Fassungen:** Der jetzige Stand ist als solcher markiert (nichts wiederherzustellen), die anderen
  Einträge nennen, was danach geändert wurde.
- **Am Handy** ist der Speichern-Knopf eine Leiste am unteren Rand; unter dem Seitenende verdeckt sie nichts.

## [0.25.0] – 2026-12-22

### Absender und Domains
- **Neue Seite „Absender“** (Verwaltung): Name, Adresse, Antwort-Adresse, Mailserver und DKIM-Weg („Newslettersystem
  signiert selbst“ oder „Schlüssel vom Mail-Anbieter“). Je Absender die DNS-Einträge (SPF, DKIM, DMARC, MX) zum
  Kopieren mit Live-Prüfung je Eintrag; solange sie nicht passt, warnen Test-Mail und Freigabe. Auch im Assistenten
  (`senders`, `sender_dns`, `sender_save`, `sender_assign`, `sender_default`, `sender_delete`).
- **Mailserver sind nur noch der Zugang.** Newsletter wählen einen Absender; `mail_server_assign` und
  `mail_server_default` sind durch `sender_assign` und `sender_default` ersetzt.
- **Beim Update** wird aus jedem Mailserver ein Absender mit seinem Namen und seiner Adresse; Standard und Zuweisung je
  Newsletter bleiben. Niemand versendet danach anders.

### KI-Hilfe im Mail-Editor
- **Vorschläge von Claude** zum Neuschreiben, Überarbeiten und Reparieren einer Mail, auch im Assistenten (`ai_assist`).
  Geändert wird erst nach „Übernehmen“. Einzurichten unter „Server“ (eigener Claude-Schlüssel, Modell, Tageslimit).

### Englische Adressen
- **Alle Adressen sind jetzt englisch.** Die Verwaltung liegt unter `/admin/` (vorher `/verwaltung/`), Leserseiten unter
  `/subscribe`, `/confirm`, `/unsubscribe` und `/c/<kennung>/…` (vorher `/anmelden`, `/bestaetigen`, `/abmelden`,
  `/k/<kennung>/…`), die Schnittstelle für Websites unter `/api/website/subscribe` und `/api/website/preregister`.
  Oberfläche und Mails bleiben deutsch.
- **Alte Adressen funktionieren weiter:** Links aus verschickten Mails (auch die Ein-Klick-Abmeldung), Einladungslinks,
  Lesezeichen, die installierte App, Sitzungen und ältere Kopien der PHP-Bibliothek. Niemand muss sich neu anmelden.
- **Vorgeschalteten Proxy anpassen:** Wer die Bremse aus `deploy/proxy/nginx.conf.example` nutzt, übernimmt die neue
  Zeile `location ~ …`, sonst werden die neuen Adressen nicht gebremst.
- **Rückweg:** Eine ältere Version kennt die neuen Adressen nicht; Links in Mails, die nach dem Update verschickt
  wurden, gehen nach einem Rückweg ins Leere.

### Geändert
- **Anmeldeseite: längere Einleitung.** Unter „Einstellungen“ fasst die Einleitung jetzt bis zu 1.000 Zeichen,
  Zeilenumbrüche bleiben als Absätze erhalten. Dort steht nun auch der Satz neben dem Häkchen samt Stand (nur zum
  Lesen), auch im Assistenten.
- **Statuszeile der Sicherheitsprüfung einstellbar.** „Sicherheitsprüfung abgeschlossen.“ lässt sich je Newsletter und je
  Einbindung (Anmeldeseite, Formular) ein- oder ausblenden, vorerst im Assistenten (`status_line_save`). Vorgabe ist
  unsichtbar, Fehler stehen immer da. Eingebaute Formulare folgen ohne neuen Code; das gilt nach dem Update auch für Code
  aus 0.21 und früher, der die Zeile bisher immer zeigte. Code, der mit 0.22 bis 0.24 kopiert wurde, enthält
  `data-status="screen-reader"` und bleibt versteckt, bis er neu eingefügt wird.
- **Newsletter umbenennen ohne Alles-Recht.** Wer das Recht „Name eines Newsletters ändern“ hat, findet die Seite
  „Newsletter“ jetzt auch in der Verwaltung und kann dort seine Newsletter umbenennen (bisher nur im Chat). Anlegen,
  Stilllegen, Löschen und Gruppen bleiben bei Personen, die alles verwalten dürfen.
- **Rollen statt Rechtegruppen je Newsletter.** Eine Person bekommt je Newsletter eine oder mehrere Rollen; eine Rolle
  gilt bei jedem Newsletter gleich (Seite „Personen & Rechte“, Reiter „Rollen“; im Assistenten `roles`, `role_save`,
  `role_delete`). Das Update übernimmt die bisherigen Rechtegruppen: gleiche Gruppen verschiedener Newsletter werden eine
  Rolle, abweichende behalten den Namen mit Zusatz. Niemand bekommt dabei ein Recht dazu oder verliert eines. Wer bei
  einem Newsletter bisher gar kein Recht hatte, sieht ihn jetzt nicht mehr. Die Auswahl einzelner Adresslisten je Gruppe
  entfällt.
- **Rollen für ganze Newsletter-Gruppen.** Wer alle Newsletter verwaltet, gibt einer Person auf ihrer Seite (im
  Assistenten `person_newsletters` mit `group_roles`) Rollen für eine Gruppe; sie gelten auch bei später
  hinzukommenden Newslettern. Beim Löschen einer Gruppe steht dabei, wer seine Rollen dafür verliert.
- **Vor dem Update prüfen:** `newsletter access preflight` sagt, ob die Umstellung möglich ist. Schlägt die Prüfung beim
  Update fehl, ändert sich nichts und die bisherige Version läuft weiter.
- Ohne freigegebenen Newsletter steht nach der Anmeldung „Ihnen ist noch kein Newsletter freigegeben.“
- `deploy/compose/update.sh` spielt die Datenbank-Änderungen ein, bevor es die laufende App ersetzt.
- Ein Tag hat nie eine eigene Bestätigung: Wer sich über ein Formular oder die Schnittstelle mit einem Tag einträgt und den
  Newsletter schon bestätigt hat, bekommt den Tag sofort (kurze Info-Mail „Sie sind bereits angemeldet“); alle anderen
  bekommen die eine Bestätigungs-Mail zum Newsletter, und derselbe Klick setzt den Tag. Eine Adresse bekommt pro
  Newsletter höchstens eine Bestätigung, auch über ein zweites Formular. Wer einen Tag selbst zurückgenommen hat, bekommt
  ihn über ein Formular nicht wieder. Die Zuordnung eines Tags durch das Personal (Oberfläche und Assistent) gilt sofort und
  schickt nie eine Mail; „mit Bestätigungs-Mail“ gibt es nur noch für den Newsletter selbst (für Tags antwortet die
  Schnittstelle mit 422). Alte Tag-Bestätigungen in der Warteschlange werden beim erneuten Senden verworfen.
- Auf der Seite einer Adresse steht die Herkunft nur noch im Verlauf; das Protokoll des Objekts heißt dort „Im Protokoll
  ansehen“.

- Einstellungen: Das Feld „Name des Newsletters“ ist weg; der Name wird nur noch auf der Seite „Newsletter“ geändert
  (Umbenennen). Die Route `POST /verwaltung/api/newsletter/{id}/name` entfällt; der Assistent ändert den Namen einer
  Liste weiter mit `newsletter_aendern`. Das Recht „Name eines Newsletters ändern“ heißt jetzt „… im Chat ändern“.
- Die Startadresse `/` führt zur Anmeldung der Verwaltung (angemeldet: zur Übersicht) statt zur Anmeldeseite; auf der
  Adresse eines Kunden bleibt `/` bei der Anmeldeseite.
- Neu: Schalter „Anmeldeseite“ je Newsletter (Einstellungen; Assistent: `newsletter_settings_save` mit `signup_page`,
  erst nach dem Ja der Person). Aus: `/anmelden` und `/api/anmelden` antworten mit einer neutralen Seite bzw. 404;
  Formulare, Website-Anbindung sowie Bestätigungs- und Abmelde-Links in Mails gehen weiter, ihre Seiten bieten die
  Anmeldung nicht mehr an. Migration 0067. Die neutrale Seite sieht aus wie die übrigen Leserseiten (hell und dunkel).
  Ein umgelegter, noch nicht gespeicherter Schalter zeigt „Noch nicht gespeichert“ mit eigenem Knopf „Übernehmen“;
  beim Verlassen der Seite fragt die Verwaltung nach.
- Trägt sich eine Adresse über ein Formular ein, die den Newsletter schon abonniert hat (gleiches oder anderes
  Formular), gibt es keine Bestätigungs-Mail mehr, sondern eine kurze Info-Mail „Sie sind bereits angemeldet“ (bei einem
  neuen Tag: „… und erhalten jetzt zusätzlich Informationen zu <Tag>“). Der Tag gilt sofort. Die Info-Mail ist unter
  „Mails an Leser“ als „Schon angemeldet“ änderbar (Assistent: `signup_mail_read` mit `already_subscribed`) und geht
  höchstens einmal in 24 Stunden an dieselbe Adresse. Die Antwort des Formulars ist für jede Adresse gleich: „Danke!
  Bitte schauen Sie in Ihr Postfach.“; ob jemand schon bekannt ist, steht nur in der Mail.
- Eintragung über ein Formular mit Tag meldet jetzt auch beim Newsletter an: Wer sich einträgt und bestätigt (oder ohne
  Bestätigungs-Mail eingetragen wird), ist Abonnent und hat den Tag; die Oberfläche zeigt ihn nicht mehr als „kein
  Newsletter“. Das Update macht bestehende, bestätigte Tag-Eintragungen mit Status „ohne“ zu Abonnenten (Migration 0062);
  Abgemeldete, Bereinigte und Unbestätigte bleiben, wie sie sind. Sendungen an einen Tag erreichen nur noch Abonnenten:
  wer sich vom Newsletter abmeldet, bekommt auch keine Tag-Sendung mehr.

### Neu
- Anmeldung: Der Browser bietet den Passkey jetzt direkt im E-Mail-Feld zum Ausfüllen an (etwa in Safari). Der Knopf
  „Mit Passkey anmelden“ bleibt.
- Übersicht: drei Diagramme (Angemeldete Empfänger, Anmeldungen und Abmeldungen, Letzte Versände) für 30 Tage oder
  12 Monate. Ein Klick öffnet die Großansicht mit genauen Zahlen, dem Zeitraum „Alles“ und einer Tabelle; jedes
  Diagramm hat einen Text für Vorlesegeräte. Die Warnungen stehen jetzt als eine Zeile oben („Keine Hinweise“ bzw.
  „2 Hinweise … Ansehen“). Der Assistent kennt das Werkzeug `overview` mit denselben Zahlen und Reihen
  (`GET /verwaltung/api/overview/series`). Keine neue Datenbank-Tabelle.
- Vorlagen: Im Entwurf „Als Vorlage speichern“, unter „Entwürfe“ „Aus Vorlage“ legt daraus einen neuen Entwurf an
  (Bausteine und Text, ohne Empfänger; Betreff aus der Vorlage, frei änderbar). Menüpunkt „Vorlagen“ mit Vorschau,
  Umbenennen und Löschen. Rechte wie bei „Versand bearbeiten“. Auch über den Assistenten (`template_save`,
  `template_list`, `template_rename`, `template_delete`, `draft_create_from_template`, `draft_read`).
- Entwürfe lassen sich mit Bausteinen gestalten („Mit Bausteinen gestalten“); die Bausteine werden mit dem Entwurf
  gespeichert, auch über den Assistenten (`entwurf_speichern` mit `blocks`).
- Entwurfsansicht: Ändert man den Entwurf nach der Test-Mail, steht dabei, dass der bisherige Code nicht mehr gilt und
  eine neue Test-Mail nötig ist. Im Kopf steht der Speicherstand nur noch einmal (daneben „Im Protokoll ansehen“).
- Empfänger löschen: in der Liste mehrere ankreuzen und „Löschen“ wählen, oder auf der Seite eines Empfängers. Der
  Dialog nennt die Anzahl und die Adressen und erklärt den Unterschied zum Abmelden. Gelöscht werden die Adresse mit
  Abos, Tags, Verlauf, Einwilligungsnachweis, offenen Bestätigungen und Vormerkungen; Berichte behalten nur Zahlen,
  das Protokoll nennt nur die Anzahl. Wahlweise (Standard aus) wird die Adresse gesperrt: Dann lässt sie sich weder
  über die Website noch per Import oder Zuweisen wieder eintragen; gespeichert wird nur ein Prüfwert. Die Sperre hebt
  nur auf, wer sie beim „Empfänger hinzufügen“ ausdrücklich aufhebt. Neues Recht „Empfänger endgültig löschen“ (bei
  bestehenden Kunden für die Gruppen, die Gruppen verwalten dürfen). Der Assistent kann dasselbe mit
  `contact_delete`. Neue Tabelle `blocked_addresses`; ein älteres Abbild ignoriert sie und die Sperre.
- Empfänger löschen, nach der Abnahme: Die Sperre gilt auch für „Adresse ändern“ (Hinweis statt Mail, Aufheben nur
  bewusst durch wer löschen darf), und ein Bestätigungs-Link für eine inzwischen gesperrte Adresse gilt nicht mehr. Beim
  Löschen aller Treffer eines Filters wird nichts gelöscht, wenn inzwischen mehr Empfänger passen als bestätigt. Auf der
  Seite eines Empfängers ist „Löschen“ jetzt hervorgehoben und „Empfänger abmelden“ zurückgenommen.
- Protokoll: Auf Entwurf, Empfänger, Person, Tag, Formular und Mailserver steht „Zuletzt geändert von … · Verlauf
  ansehen“ (für wer das Protokoll sehen darf); der Link öffnet das Protokoll für genau dieses Objekt, mit „Zurück“.
  Das gefilterte Protokoll lässt sich als Tabelle herunterladen (ohne Empfänger-Adressen). Einträge, die älter als
  zwei Jahre sind, werden täglich gelöscht.
- Ein Formular braucht keinen Tag mehr: „Kein Tag – nur zum Newsletter anmelden“ meldet Besucher direkt zum Newsletter an.
- Bei jeder Adresse zeigt der Verlauf, über welchen Weg sie kam (Formular mit Namen, Anmeldeseite, Website, Import, von
  Hand). Ein zweites Formular erscheint als eigene Zeile.
- Notizen je Adresse: auf der Seite der Adresse und im Assistenten (`contact`, `contact_note_save`). Die Person sieht sie nie.
- Ein Formular lässt sich auch ohne Test freischalten („Sie haben dieses Formular noch nicht getestet.“ – nach dem Freischalten kann sich jeder eintragen). Der
  Test bleibt freiwillig. Beim Anlegen ist „Sofort für alle freischalten“ vorgewählt; im Assistenten gibt es dafür
  `publish` bei `optin_way_save`, und `optin_way_publish` verlangt keinen Test mehr.
- Der Code für die Website hat feste Klassen (`nl-form`, `nl-email`, `nl-consent`, `nl-turnstile`, `nl-submit`,
  `nl-status`; kein CSS dabei, die Liste steht in der Einbau-Anleitung). Das E-Mail-Feld zeigt „E-Mail-Adresse“ als
  Platzhalter und hat einen zugänglichen Namen statt eines sichtbaren Labels.
- Menüpunkt „Medien“: Bilder hochladen, festen Link kopieren, Beschreibung eintragen, ersetzen (mit Rückweg für
  30 Tage) und löschen. Wer nicht alle Newsletter bearbeiten darf, in denen ein Bild steckt, kann es nur ansehen
  und die Beschreibung ändern. Auch über den Assistenten.
- Beim Hochladen in „Medien“ zeigt der Dialog Vorher und Nachher (z. B. „5,8 MB → 201 KB · JPEG, 1200 px breit“),
  was sich geändert hat („Transparenz bleibt erhalten“), den Dateinamen im Link und lässt Bilder per Ziehen und
  Ablegen aufnehmen. Die Seite eines Bildes nennt immer, wie es hochgeladen wurde.
- „Medien“ zeigt Abrufe je Bild: gesamt, je Tag der letzten 30 Tage und zuletzt abgerufen, ohne Bezug zu einer Person.
  Ein Abruf ist kein Öffnen. Auch über den Assistenten (`media_list`, `media_get`).
- Intern: Die Bytes der Medien laufen über eine Speicherschicht (Schnittstelle mit der Umsetzung „Datenbank“, Migration
  0056). Für Nutzer ändert sich nichts; eine zweite Umsetzung (Datei-Ablage, S3) ist nicht gebaut.

- Empfänger im Entwurf in drei Fächern: „Muss alle haben“, „Muss mindestens einen haben“ und „Darf keinen haben“, zum
  Beispiel „A und (B oder C), aber nicht D“. Die Zahl im Entwurf, die Liste und der Versand nutzen dieselbe Regel.
  Bisherige Entwürfe gehen an dieselben Adressen wie vorher. Auch über den Assistenten (`tags_all`, `tags_any`,
  `tags_none`). Rückweg: Ein älteres Abbild liest das Fach „Darf keinen haben“ als „oder“.
- Im Entwurf steht, wer die Mail bekommt und wer nicht dabei ist, mit dem Grund (zum Beispiel abgemeldet oder noch
  nicht bestätigt). „Liste ansehen“ öffnet genau diese Personen.

### Sicherheit

- Die Stundengrenze für Bestätigungs- und Link-Mails gilt je Kunde (200) und je Absenderadresse (30).
  Wer sie erreicht, sieht einen Hinweis und kann es später erneut versuchen.
- Ohne Bestätigungs-Mail brauchen gehostete Anmeldeseiten und eingebettete HTML-Formulare die vorhandene
  Torwache-Prüfung. Bei PHP kann die vorhandene Turnstile-Prüfung übernehmen. Aktivieren Sie vor einem
  Update den Schutz für die betroffenen Wege. Der Assistent fragt vor dem Abschalten der Bestätigungs-Mail nach.

### Geändert
- Große Importe werden deutlich schneller gelesen. Ein Import nimmt höchstens 400.000 Zeilen und ein ZIP entpackt
  zusammen höchstens 50 MB; was größer ist, wird mit einem Hinweis abgelehnt.
- Mailserver: Es gibt genau einen Standard für alle Newsletter. Einem Newsletter lässt sich unter „Mailserver“ mit
  „Dieser Newsletter versendet über“ ein anderer zuweisen; ohne Zuweisung gilt der Standard. Anlegen, Ändern, Löschen
  und den Standard wählen darf nur, wer alle Newsletter verwaltet. Die Auswahl „Versenden über“ im Entwurf und
  „Mailserver einem anderen Kunden zuweisen“ entfallen; „Für mehrere Kunden“ samt Freigabe und eigenem Absender je
  Kunde ebenso. Beim Update verschickt jeder Newsletter weiter über denselben Server mit demselben Absender (ein
  eigener Absender auf einem gemeinsamen Server wird ein eigener Eintrag). Assistent: neu `mail_server_assign`,
  `mail_server_share` entfällt.
- Empfängerfilter, „keine Treffer“ nennt wieder die Ursache: „Niemand hat „Konzerte“ und „Vorstand“ zugleich.“ bei Tags,
  die keine Person gemeinsam hat, sonst welche Filter nicht zusammenpassen. Führen zwei Schritte zu denselben Empfängern,
  steht nur einer da. Ein Schritt ist die Hauptaktion (dunkel), das Zurücksetzen ein ruhiger Link und ohne Suche
  „Alle Filter zurücksetzen“.
- Empfängerfilter, „keine Treffer“: Jeder Vorschlag nennt, wie viele Empfänger es dann wären, und wird nur gezeigt,
  wenn es mindestens einen gibt („Ein passender Tag reicht“ wirft das Fach „mindestens einen“ nicht mehr mit den
  Pflicht-Tags zusammen). Bei nur einem Filter gibt es eine Hauptaktion statt zwei gleich wirkender Knöpfe. In der
  Tag-Auswahl schließt Escape zuerst die Vorschlagsliste. Alte Links mit „zustellbar“ zeigen „Zustellbarkeit: …“.
- Cloudflare Turnstile: Site Key und Secret Key gehören zum Formular und stehen im Formular-Dialog untereinander,
  benannt wie in Cloudflare. Das Feld „Turnstile-Geheimnis“ in den Einstellungen entfällt; ein dort gespeicherter Wert
  wird beim Update in jedes Formular mit Sicherheitsprüfung übernommen. `optin_way_save` kennt `turnstile_secret_key`,
  die PHP-Bibliothek bei `subscribe` und `preregister` den Parameter `form`.
- Mehrere Formulare auf einer Seite laden die Sicherheitsprüfung (`api.js`) nur einmal, und erst wenn jemand ein Formular
  benutzt. Zuvor hat jedes Formular sein eigenes Skript und sein eigenes Widget beim Laden der Seite gestartet.
- Eine Adresse bekommt je Newsletter nur eine Bestätigungs-Mail. Ist sie schon bestätigt, wird ein weiterer Tag ohne
  Bestätigung gesetzt (Abonnenten bekommen die Info-Mail „Sie sind bereits angemeldet“); läuft schon eine Bestätigung, gilt ein Klick für alles.
- Fotos aus dem Chat landen in „Medien“ und werden nicht mehr nach 7 Tagen gelöscht. Vorhandene Fotos und ihre
  Links bleiben. `foto_uebernehmen` heißt jetzt `media_upload` (der alte Name geht weiter).
- Bilder werden höchstens einen Tag zwischengespeichert, damit ein ersetztes Bild bei den Lesenden ankommt.
- Website-Anbindung mit der PHP-Bibliothek: Bibliothek und `newsletter.php` neu herunterladen, damit PNG- und
  GIF-Bilder mit dem richtigen Dateityp ausgeliefert werden.
- Die Seite „Newsletter“ (früher „Kunden“) heißt in Menü, Überschrift, Knöpfen und Meldungen einheitlich Newsletter;
  ebenso die Titel der Assistenten-Werkzeuge zum Anlegen, Umbenennen, Stilllegen und Löschen.
- Das Fenster „Endgültig löschen“ bei einem schon stillgelegten Newsletter bietet kein „Stilllegen“ mehr an,
  sondern sagt, dass er schon stillgelegt ist. Solange noch Mails unterwegs sind, bleibt „Endgültig löschen“ gesperrt.

### Behoben

- Wer sich abgemeldet hatte, meldet sich auch bei mehreren Newslettern wieder bei dem an, den er verlassen hat.
- Die Rückfrage beim Abmelden nennt den Weg zurück, statt ihn auszuschließen.
- Werden zwei Vorschauen im selben Moment gespeichert (Vergleich beim Umwandeln), schlägt keine mehr mit „gerade nicht
  anzeigen“ fehl.
- Nach dem Umwandeln in Bausteine zeigt der Editor bei „Rückgängig“ und bei „Frühere Fassungen“ → „Wiederherstellen“
  wieder die alte Mail (in „Text ändern“) statt einer leeren Fläche.
- Seitenwechsel auf einem sehr ausgelasteten Gerät: Fällt die Schiebe-Animation aus, wird kein Fehler mehr gemeldet.
- Am Handy ist eine Mail im Entwurf nicht mehr rechts abgeschnitten: Die Ansicht startet dort in „Handy“-Breite.
- „In Bausteine umwandeln“: Bilder aus „Medien“ werden jetzt wirklich zu „Bild“-Bausteinen (bisher blieben sie immer
  HTML-Stück); der Satz dazu im Dialog stimmt jetzt.
- Formular-Code ohne Sicherheitsprüfung enthält nichts mehr zu Cloudflare Turnstile (vorher blieben ein leeres Feld,
  ein Feldname im PHP-Beispiel und die Klasse `nl-turnstile` im Hinweis stehen). Mit dem Schutz vor automatischen
  Anmeldungen heißt das Feld der Prüfung `nl-check`; Code mit Schutz bitte neu einfügen, falls die Seite `nl-turnstile` gestaltet.
- Formular-Code mit dem Schutz vor automatischen Anmeldungen nennt nichts mehr nach Turnstile (Objekt
  `window.nlProtection`, Antwort als `check`). Bereits eingefügter Code mit Schutz funktioniert weiter.
- Medien: Bricht „Ersetzen“ oder „Frühere Fassung zurückholen“ ab oder laufen zwei Aufrufe gleichzeitig, bleibt der
  alte oder der neue Stand ganz erhalten; keine Fassung geht mehr verloren. Nach einem Rückweg auf ein älteres Abbild
  stimmen die Dateigrößen beim nächsten Start wieder.

## [0.17.0] – 2026-12-20

### Neu
- Newsletter stilllegen und endgültig löschen (nur für Betreiber): „Stilllegen“ schaltet einen Newsletter ab (keine
  Anmeldung, kein Versand, alles bleibt gespeichert) und lässt sich mit „Wieder einschalten“ zurücknehmen. „Endgültig
  löschen“ ist auch direkt aus einem aktiven Newsletter möglich: Der Dialog zeigt vorher, was verschwindet (Personen,
  Versände, Entwürfe), bietet die Einwilligungsnachweise als CSV zum Herunterladen an und verlangt den Namen des
  Newsletters, ein Häkchen und die Bestätigung per Mail. Personen, die nur in diesem Newsletter waren, werden mit
  gelöscht. Der erste Newsletter bleibt (über ihn laufen Anmelde- und Einladungsmails). Der Assistent kann dasselbe
  mit `customer_archive`, `customer_restore`, `customer_delete` und `customer_consent_proofs`.
- „Personen & Rechte“: Eine Person lässt sich ohne Einladungsmail anlegen. Der Einrichtungslink wird dann angezeigt
  und von Hand weitergegeben (48 Stunden, einmal benutzbar); später auch auf der Seite der Person, solange sie noch
  nicht eingerichtet ist. Der Assistent (`person_create`) legt Personen an, zeigt aber nie einen Link.
- „Zugang zurücksetzen“ auf der Seite der Person: Die Person bekommt einen Link per E-Mail. Bis sie ihn benutzt, gilt
  der alte Zugang; danach gelten das alte Passwort und die alten Passkeys nicht mehr. Der Assistent kennt
  `reset_access`. Geht die E-Mail nicht raus, sagt die Seite das jetzt, statt Erfolg zu melden.

### Entfernt
- **Update nur noch ab v0.12.0.** Ältere Installationen aktualisieren zuerst auf v0.16.0 und dann auf diesen Stand.
  Der Grund: Die einmalige Übernahme der alten `.env`-Werte (Texte, Farbe, Einwilligungsstand, Rückmeldung,
  Prüfadressen, Mailserver samt Absender und Grenzen, Website-Schlüssel, Schalter der Installation) gibt es nicht mehr.
  Diese Werte stehen seit dem ersten Start einer Fassung ab v0.12.0 in der Datenbank und gelten dort, wie sie unter
  „Einstellungen“ und „Mailserver“ stehen.
- Die Variablen `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_PASS`, `SMTP_FROM`, `NEWSLETTER_SENDER_NAME`,
  `NEWSLETTER_SEND_PER_MINUTE`/`_HOUR`/`_DAY`, `NEWSLETTER_SIGNUP_HEADING`/`_INTRO`/`_BUTTON`, `NEWSLETTER_TOPIC`,
  `NEWSLETTER_ACCENT_COLOR`, `NEWSLETTER_CONSENT_VERSION`, `NEWSLETTER_REPORT_TO`, `NEWSLETTER_MCP_TEST_ADDRESSES`,
  `NEWSLETTER_MCP_HTTP`, `NEWSLETTER_FOTO_QUELLEN`, `NEWSLETTER_TRUSTED_PROXIES`, `NEWSLETTER_WEBSITE_KEY` und
  `NEWSLETTER_TURNSTILE_SECRET` werden nicht mehr gelesen, auch nicht geprüft oder gewarnt. Wer sie noch in der `.env`
  hat, kann sie löschen (`settings.sh --unset NAME`); sie schaden nicht.
- Swarm: die Zusatzdateien `stack.smtp-pass.yaml` und `stack.database-url.yaml` sowie die Secrets für Website-Schlüssel
  und Turnstile im Stack. Compose und Swarm reichen die entfernten Variablen nicht mehr an das Programm durch.
- Die Datenbank-Spalten, die die Übernahme als erledigt markierten (`env_uebernommen` und Verwandte), bleiben in dieser
  Fassung stehen, damit ein Rückweg auf die vorige Fassung funktioniert; eine spätere Fassung entfernt sie.

### Geändert
- Auswahlleiste bei Entwürfen und Empfängern: Sie sitzt jetzt am unteren Rand unter der Liste und schiebt beim ersten
  Haken keine Zeile mehr weg; am Handy ist sie nur noch etwa halb so hoch. Nach dem Löschen springt der Tastaturfokus
  auf die Meldung, und ein Hinweis zu einer früheren Aktion verschwindet, sobald man weiterarbeitet.
- Statt „Einladung offen“ steht bei Personen, die noch keinen Zugang eingerichtet haben, „noch nicht eingerichtet“.
  Neue Datenbank-Spalte `setup_links.replaces_access`; ein älteres Abbild ignoriert sie.
- „Gruppen und Rechte“: Der Knopf heißt „Ändern“ (das Fenster ändert Name und Beschreibung), der Fenstertitel
  „Gruppe ändern“.

## [0.16.0] – 2026-12-20

### Neu
- „Protokoll“ ist ein eigener Punkt unter „Verwaltung“ (vorher ein Reiter in „Personen & Rechte“, die alte Adresse
  leitet weiter): wer wann was getan hat, in Worten, mit Verweis zum Objekt, nach Tagen gruppiert. Filtern nach
  Person, Bereich, Aktion, Zeitraum und Objekt, ältere Einträge über „Mehr laden“. Auch über den Assistenten
  (`audit_log`). Empfänger-Adressen erscheinen dort nicht.
- Das Protokoll zeigt auch Anmeldungen: wer sich wann von welchem Gerät angemeldet oder abgemeldet hat, abgemeldete
  Geräte und fehlgeschlagene Versuche (mit Weg, nie mit der Adresse des Besuchers). Unbekannte Adressen hinterlassen
  keine Spur. Filter „Anmeldungen“ unter „Bereich“.

- Die Seitenleiste lässt sich am Laptop auf Symbole einklappen (Knopf oben links oder ⌘B bzw. Strg+B). Die Namen
  erscheinen beim Zeigen und mit der Tastatur, der Zustand bleibt gemerkt. Am Handy bleibt das Menü wie bisher.

### Geändert
- Ein Entwurf nutzt ab 1280 px die ganze Fensterbreite.
- Tag-Liste: Die Spalte heißt „Personen“, die Liste ist höchstens 880 px breit (Zahl und „Bearbeiten“ rücken näher an den
  Namen), und ein Tag ohne Personen zeigt grau „Noch niemand“ statt eines Links „0 Personen“ (Karte 7E084740).

## [0.15.0] – 2026-12-20

### Geändert
- Ein Tag ist ein Empfängerfilter: Ein Versand an einen Tag erreicht alle angemeldeten Personen mit diesem Tag, gleich
  ob er importiert, von Hand gesetzt oder selbst eingetragen wurde. Schon importierte Tags zählen ohne neuen Import.
  Wer nur vorgemerkt ist, bekommt wie bisher nur, wofür er sich selbst eingetragen hat.
- „Personen & Rechte“: Der Verlauf je Person nennt Kunde und Inhalt jeder Änderung und zeigt auf Wunsch alle
  Einträge. Bei gesperrten und entfernten Personen steht dabei, dass Zuordnung und Gruppen gespeichert bleiben.
  Überall heißt es jetzt „Person“ statt „Benutzer“.
- Entwurf am Laptop (ab 1280 px): Das Textfeld ist wieder höher und lässt sich größer ziehen. Die Tags zur
  Auswahl der Empfänger öffnen sich über „Tags wählen“; wer die Mail bekommt, steht immer da. Wer einen Entwurf nur ansehen darf, sieht die Vorschau jetzt ganz.

### Behoben
- Mailchimp-Import: Der Bericht spricht nach dem Speichern in der Vergangenheit, die Spaltenköpfe in „Je Status“
  haben am Handy Abstand, und beim Kontakt steht als Einwilligungstext „aus Mailchimp übernommen“.

## [0.14.0] – 2026-12-20

### Neu
- Entwürfe: Mehrere Entwürfe lassen sich abhaken und zusammen löschen oder (wer alle Kunden verwaltet) einem anderen
  Kunden zuweisen. Das Löschen fragt mit den Betreffzeilen nach und ist endgültig; freigegebene und verschickte
  Newsletter bleiben, die Meldung nennt sie. Löschen gibt es auch im geöffneten Entwurf und für den Assistenten
  (`draft_delete`, erst nach dem Ja der Person). Die Auswahlleiste bleibt beim Scrollen unter der Kopfzeile
  sichtbar, auch bei den Empfängern.
- Auf „Empfänger“ lassen sich Tags in drei Fächern kombinieren und mit Status, Gruppe, Herkunft, Zeitraum und
  Zustellbarkeit eingrenzen. Die Vorschau zeigt die Regel und die Trefferzahl. Der Link behält die Auswahl.
  Der Assistent nutzt dieselben Filter über `contacts`.
- Empfängerfilter: Der Chip in der Leiste liest sich als Satz, „keine Treffer“ nennt, welche Einschränkung alle ausschließt,
  „Unzustellbar“ wählt man nur noch unter „Status“, und der Fokus bleibt im gewählten Fach.
- Mailchimp-Import: übernimmt die Spalte `TAGS` (fehlende Tags werden angelegt) und ergänzt bei erneutem Import
  fehlende Nachweise. Der Probelauf zeigt Tags mit Personenzahl, übernommene Angaben und nicht übernommene Spalten.
  Auch über den Assistenten.
- Import-Dialog, Probelauf und Assistent sagen jetzt dazu: „Beim Import werden keine Mails verschickt. Schon
  freigegebene Newsletter gehen nicht an die neuen Kontakte.“

### Behoben
- „Verbindung testen“: SPF gilt nur noch als „in Ordnung“, wenn der Eintrag die Adresse des Mailservers erlaubt.
  Sperrt er jeden Versand, steht „falsch“; lässt es sich nicht feststellen, „offen“ samt Anleitung. Für DKIM wird
  ohne Selector kein Platzhalter-Name mehr zum Kopieren angeboten.

## [0.13.0] – 2026-12-20

### Geändert
- Ein angehaltener Versand lässt sich korrigieren (Betreff, Text, HTML). Die neue Fassung geht nur an die noch
  offenen Empfänger und erst nach einer Test-Mail mit ihrem Freigabe-Code.
- Das Recht „Name eines Newsletters ändern“ gilt nicht mehr nur im Chat.
- „Personen & Rechte“: Jede Person hat eine Seite, auf der sich alles ansehen und ändern lässt, auch wenn sie
  gesperrt, noch nicht angemeldet oder entfernt ist. Die Liste hat je Person nur noch „Bearbeiten“; die Dialoge in
  der Liste entfallen.

### Neu
- Versendete Newsletter „als neuen Entwurf übernehmen“; der versendete und sein Bericht bleiben.
- Rechtegruppen umbenennen und beschreiben; den Namen des Newsletters unter „Einstellungen“ ändern.
- Über den Assistenten: Kunden umbenennen, Einstellungen eines Kunden ansehen und ändern, Rechtegruppen ansehen und
  ändern, versendete Newsletter übernehmen.
- Auf der Seite je Person: Name und Anmelde-Adresse ändern, von allen Geräten abmelden, „Verwaltet alle Kunden“
  sowie Anmeldung, Geräte und Verlauf. Wer schon eine Anmeldung eingerichtet hat, erfährt an der bisherigen Adresse
  von einer neuen. Auch über den Assistenten.

## [0.12.0] – 2026-12-20

### Geändert
- Der Ordner auf dem Server bleibt klein: Die Anleitung klont nur den Branch `deploy` ohne Geschichte, neue
  Betriebsdateien holt `scripts/pull-deploy.sh`. Bestehende Ordner einmalig verkleinern: Deploy-Anleitung,
  „Bestehenden Ordner verkleinern“.
- `NEWSLETTER_BACKUP_KEEP` legt fest, wie viele Sicherungen in `backups/` bleiben (Standard wie bisher 14).

### Neu
- „Mailserver“: „Verbindung testen“ prüft je Server Anmeldung, Verschlüsselung und Absender Schritt für Schritt und
  die DNS-Einträge der Absender-Domain (SPF, DKIM, DMARC, MX), mit dem, was einzutragen ist. Es wird keine Mail
  gesendet. Auch über den Assistenten.
- Gemeinsame Mailserver: Ein genutzter Server wird erst nach einer Test-Mail mit den neuen Angaben umgestellt;
  freigegebene Versände behalten Absender und Server (bei neuem Postausgang angehalten, bis sie fortgesetzt werden),
  Berichte den Servernamen. Ein stockender Versand nennt den Grund, ebenso der Assistent bei einem durch die
  Serverumstellung angehaltenen Versand.
- Gemeinsame Mailserver: Wer alle Kunden verwaltet, richtet einen Mailserver einmal ein und gibt ihn für alle oder
  einzelne Kunden frei, auf Wunsch mit eigenem Absender. Kunden wählen ihn als Standard, ohne Zugangsdaten zu sehen.
  Rückweg: Sobald ein gemeinsamer Mailserver angelegt ist, läuft die Vorversion nicht mehr mit dieser Datenbank.
- `setup.sh` bietet die tägliche Sicherung an (Frage im Dialog, sonst `--daily-backup`); bestehende Installationen:
  `sudo scripts/daily-backup.sh` (Compose: `--compose`).

### Behoben
- Ein vorhandener Mailserver lässt sich nachträglich für mehrere Kunden freigeben (Häkchen „Für mehrere Kunden“ beim
  Bearbeiten, auch über den Assistenten). Zugangsdaten und Passwort bleiben, der bisherige Kunde nutzt ihn weiter.
  Zurückstellen lässt sich das nicht.
- Verwaltung am Laptop: Überblicksseiten passen ganz ins Fenster, nur lange Listen scrollen in sich. Beim Entwurf
  stehen Schreiben, Vorschau und „Test und Freigabe“ nebeneinander.
- Karten gesperrter und entfernter Personen sind nicht mehr blass (gut lesbar). Wer eine solche Person neu einlädt,
  liest, dass sie gesperrt oder entfernt ist und wie „Entsperren“ den Zugang zurückgibt.
- Rechte je Kunde: Jede gesperrte Gruppe nennt ihren Grund, gesperrte Kästchen sind gestrichelt (auch dunkel
  erkennbar). Wer entfernt wurde, steht als „entfernt“ statt „gesperrt“ in der Liste, mit Erklärung zum grauen
  Knopf; über der Liste steht der Unterschied zwischen „Sperren“ und „Entfernen“. Gesperrte Personen lassen sich
  jetzt entfernen.
- Die Anleitung im Website-ZIP nennt die englischen Feldnamen und die Fehlerklassen, die die Bibliothek liefert.
- „Einstellungen“ lässt sich nach „Schlüsseldatei erzeugen“ wieder speichern, auch ohne Turnstile. Den
  Website-Schlüssel gibt es nur noch als Schlüsseldatei; das Feld zum Eintippen ist entfallen. Vorhandene Schlüssel
  gelten weiter.
- „Austragen“ vermerkt den Widerruf auch dann, wenn der Tag inzwischen gelöscht wurde.
- Die Seite zum Austragen sagt, was der Klick bewirkt; im Bericht bleibt nach dem Versand keine Meldung „wird
  verschickt“ stehen.
- Gruppen: Ob gespeichert wurde, steht jetzt direkt über dem Knopf der Gruppe und nicht mehr außer Sicht am
  Seitenanfang.

### Geändert
- Rechte: Niemand kann beim Einladen, bei Gruppen oder bei Rechten mehr vergeben, ändern oder wegnehmen, als er
  selbst darf. Wer mehr darf, lässt sich nur von jemandem mit mindestens so vielen Rechten ändern. Jede Person braucht
  mindestens eine Gruppe; zum Entfernen gibt es den eigenen Knopf „Entfernen“.
- Chat mit dem Assistenten: Jedes Werkzeug verlangt zusätzlich das gleiche Recht wie in der Verwaltung, zum Beispiel
  „Versände freigeben“ zum Senden. Eigene Gruppen mit Chat-Rechten ohne das passende Verwaltungsrecht bitte nach dem
  Update prüfen und das Häkchen ergänzen.
- Der Release-Kanal heißt jetzt `NEWSLETTER_RELEASE_CHANNEL` und steht nicht mehr in `.env.example`:
  Erstinstallationen nehmen `stable`. Der bisherige Name wird weiter gelesen, nichts ist zu ändern.
- Ohne `NEWSLETTER_PUBLIC_URL` startet das Programm nicht mehr und sagt, was fehlt; bisher zeigten die Links in
  den Mails dann auf `localhost`. Compose und Swarm verlangen die Angabe schon.
- Bei genau einem Empfänger heißt es „an 1 angemeldeten Empfänger“.
- Die Seite „Server“ sowie das Anlegen und Umbenennen von Kunden verlangen dieselbe Bestätigung (Passkey oder
  Passwort) wie andere sensible Änderungen; die eigene Rückfrage der Seite „Server“ entfällt. Rechte und
  Newsletter-Auswahl einer Gruppe werden zusammen gespeichert oder gar nicht.

### Neu
- Tags aus der Empfängerliste setzen, für einzelne oder mehrere Adressen, mit Bestätigungs-Mail oder ohne; vor dem
  Verschicken steht, wie viele Mails rausgehen. Abgemeldete bekommen nie eine. Kontakt-Gruppen über den Assistenten.
  Das stille Setzen von Hand ist entfallen.
- „Anderem Kunden zuweisen“ für Personen, Gruppen, Empfänger, Newsletter, Tags, Formulare, Entwürfe und Versände,
  Mailserver, Adresse in E-Mails und Website-Anbindung, mit Vorschau, was mitgeht; nur für Personen, die alle Kunden
  verwalten. Abmelde- und Bestätigungs-Links aus bereits verschickten Mails bleiben gültig.
- Seite je Person: alle Kunden mit Gruppen ansehen, hinzufügen, entfernen, verschieben. Beides auch beim Assistenten
  und über MCP (`people`, `person_customers`, `customer_assign`).
  Das Protokoll nennt Art und Namen des Zugewiesenen, die Seite einer gesperrten Person den Grund. Wer alle
  Kunden verwaltet, ändert Gruppen auf der Seite der Person („Kunden und Gruppen“).
- Spam-Einschätzung vor der Freigabe: Am Entwurf steht unter „Test und Freigabe“, ob der Newsletter nach Werbemüll
  aussieht, mit verständlichen Hinweisen (Links, Betreff, Bilder, Absender). Sie warnt nur, rechnet im eigenen
  Programm und gibt nichts an fremde Dienste. Auch im Chat mit dem Assistenten.
- Versand an mehrere Tags: Im Entwurf, beim Assistenten und über MCP lassen sich mehrere Tags wählen, verknüpft mit
  „oder“ (mindestens einer) oder „und“ (alle). „Austragen“ in einer solchen Mail entfernt die Tags der Mail, für die sich die Person selbst eingetragen hat, und die
  Seite nennt genau diese.
  Das MCP-Feld `tag` von `entwurf_speichern` heißt jetzt `tags` (Liste) mit `tag_match`.
- Die Adresse für Bestätigungen je Formular lässt sich auch im Chat mit dem Assistenten ansehen und ändern.
- Weg über die eigene Website: Alle Namen in Bibliothek und Schnittstelle sind englisch. Eine schon eingebaute ältere
  Fassung funktioniert weiter; wer die Dateien neu herunterlädt, ersetzt `newsletter.php` und `newsletter-sdk` zusammen.
- Versand an einen Tag: Im Entwurf wählbar, wer die Mail bekommt (alle Abonnenten oder die Personen eines Tags), mit
  Zahl und Vorschau. Die Mail hat einen Link zum Austragen. Auch im Chat mit dem Assistenten. Neue
  Datenbank-Migration `0033`; vor dem Update wie gewohnt sichern.
- Erste Schritte: Die Übersicht zeigt unter „Noch offen“, was nach der Installation fehlt; ohne Mailserver steht das
  oben. „Mailserver“ erklärt SPF, DKIM und DMARC und wie man sie in der Test-Mail prüft.
- Betrieb: Das Datenbank-Passwort lässt sich im Swarm auch nach einem Rückweg wechseln. Stimmt es nicht, bleibt der
  laufende Dienst unberührt. `setup.sh` fragt nicht mehr nach dem Namen des Secrets.
- Adresse in E-Mails: Je Kunde eine Standard-Adresse für die Links zum Bestätigen und Abmelden, als eigene
  Unteradresse (DNS) oder als Seite auf der eigenen Website (PHP-Bibliothek). Jedes Formular kann für den
  Bestätigungs-Link eine eigene Adresse wählen. Ohne Einstellung bleibt die Adresse des Newsletter-Systems.
  Neue Datenbank-Migration `0032`; vor dem Update wie gewohnt sichern.
- Adresse in E-Mails, Weg über die eigene Website: Fotos in Newslettern laufen über die Seite auf der Website, die
  Adresse des Newsletter-Systems steht in keiner Mail mehr. Die Dateien für die Website (`newsletter.php` und die
  PHP-Bibliothek) lassen sich in der Verwaltung unter „Einstellungen“ als ZIP herunterladen.
- Formulare: Beim Anlegen und Bearbeiten steht als erste Wahl „Adresse für Bestätigungen“: Standard des Kunden (mit
  Adresse und Weg), eigene Domain (DNS) oder eine Seite auf der eigenen Website (SDK). Der Einbau (HTML-Code oder
  PHP-Bibliothek) ist davon getrennt benannt. Neue Datenbank-Migration `0034`.
- Formulare je Kunde mit PHP-SDK oder eigener Domain, passendem Code und Einbauanleitung. Neue Formulare starten
  mit einer Testadresse und werden nach einem erfolgreichen Eintrag für alle freigeschaltet. Die Bestätigungs-Mail
  ist je Formular einstellbar. Betreff und Text des Kunden sind aus dem Formular erreichbar. Alle Schritte stehen
  auch im Chat mit dem Assistenten zur Verfügung. Neue Datenbank-Migrationen `0030` und `0031`.
- Verwaltung: „Bereinigt“ heißt jetzt überall „Dauerhaft ausgeschlossen“. Die leere Startseite führt zum ersten
  Entwurf. Nach der Test-Mail ist Schritt 1 abgehakt und der Code dran; ein Entwurf nur mit Text zeigt die Vorschau als
  Text. Unter „Versände“ steht der Zustand neben dem Betreff, „gescheitert“ erst ab 1 und bei angehaltenem Versand,
  wie viele noch offen sind.
- Anmeldeseite: Der Knopf ist auch am Rechner so breit wie das E-Mail-Feld.
- Mehrere Newsletter, Stufe C (öffentliche Wege): Gibt es mehrere öffentliche Newsletter, zeigt `/anmelden` eine
  Auswahl; `/anmelden/<kennung>` ist die Seite eines Newsletters. Jeder gewählte Newsletter wird einzeln bestätigt und
  einzeln abgemeldet, danach auf Wunsch alle. Der Website-Weg (auch PHP, `newsletter:`) nimmt den Newsletter entgegen;
  ohne Angabe bleibt alles wie bisher. Anlegen lässt sich ein zweiter Newsletter noch nicht (Stufe D).
- Der Abmeldeweg heißt überall „abmelden“ (Mail-Fuß, Betreff „Vom Newsletter abmelden“, Abmeldeseite), nicht mehr
  teils „abbestellen“.
- Betrieb: Release-Kanal wählbar (`NEWSLETTER_RELEASE_KANAL`): `stable` holt das neueste GitHub-Release, `rolling`
  den letzten Stand von main. Neue Installationen stehen auf `stable`, bestehende bleiben auf `rolling`.
- Betrieb: Schlüsselwechsel ohne Handarbeit (`settings.sh --rotate NEWSLETTER_ENCRYPTION_KEY`), gespeicherte
  Mailserver-Passwörter bleiben lesbar. Unter Compose auch `--rotate MARIADB_PASSWORD`.
- Betrieb: Erzeugte Schlüssel stehen einmal in `schluessel-sichern.txt` (0600) zum Wegsichern; den Schlüssel der
  Website-Anbindung erzeugt `setup.sh` selbst, wenn nur das Turnstile-Geheimnis angegeben ist.
- „Bestätigungs-Mail“ lässt sich je Anmeldeformular abschalten: für die Newsletter-Anmeldung unter „Einstellungen“,
  für das Vormerken je Tag unter „Tags“, beides auch im Chat mit dem Assistenten. Vorgabe bleibt an. Aus: Der Eintrag
  gilt sofort, es geht keine Mail raus, der Einwilligungsnachweis wird trotzdem gespeichert. Wer sich früher
  abgemeldet oder ausgetragen hat, bekommt weiterhin die Bestätigungs-Mail. Die PHP-Bibliothek meldet `sofort`.
  Neue Datenbank-Migration `0029`; vor dem Update wie gewohnt sichern.
- Seite je Person für die Verwaltung aller Kunden (Benutzerliste → „Kunden“): bei weiteren Kunden Zugang geben,
  Gruppen setzen, zu einem anderen Kunden verschieben, entfernen. Den letzten Kunden zu entfernen sperrt nach
  Rückfrage den Zugang. Wer neu Zugang bekommt, erhält eine Hinweis-Mail. Dasselbe im Assistenten mit den
  Werkzeugen `personen` und `person_kunde`. Alles steht im Protokoll.
- Interessentenliste: Die eigene Website kann Personen über die PHP-Bibliothek (`vormerken`) für ein Angebot
  vormerken. Erst der Klick in der Mail setzt den Tag, zum Newsletter meldet das niemanden an. Verwaltung und
  Assistent können Tags pflegen, danach filtern und exportieren. Neuer Status „kein newsletter“. Neue
  Datenbank-Migration `0028`; vor dem Update wie gewohnt sichern.
- Zwei neue Rechte in „Gruppen und Rechte“: „Name eines Newsletters im Chat ändern“ (je Newsletter) und „Kennung (Kurzname) eines
  Newsletters im Chat ändern“ (ganzer Kunde). Geändert wird vorerst im Chat mit dem Assistenten. Die Gruppe „Verwaltung“
  bekommt beide, „Adresspflege“ das erste. Neue Datenbank-Migration `0027`; vor dem Update wie gewohnt sichern.
- Verwaltung: In der Empfängerliste ist die Adresse am Handy ganz zu lesen, Suche und Status stehen bündig. Das Datum
  heißt „Eingetragen am“ statt „Angemeldet“, weil es auch bei unbestätigten Adressen steht.
- Betrieb: `update.sh` sichert vor jedem Update selbst (`scripts/backup-db.sh`, auch für die externe MariaDB im Swarm);
  zurückspielen mit `scripts/restore-db.sh`. `NEWSLETTER_BACKUP_COMMAND` ersetzt die eingebaute Sicherung wie bisher.
  Compose-Sicherungen sind jetzt Ordner mit Prüfsummen; alte `.sql.gz` lassen sich weiter zurückspielen.
- Betrieb: `settings.sh --secret KEY` (Wert verdeckt bzw. über stdin) und `--generate NEWSLETTER_ENCRYPTION_KEY`;
  `update.sh --force` rollt denselben Stand erneut aus.
- Einrichtung: `setup.sh --non-interactive`, `--answers-file`, `--reconfigure` und `--swarm-init`.
- Verwaltung: Je Kunde lassen sich unter „Einstellungen“ ein Link zur Datenschutzerklärung und einer zum Impressum
  eintragen (`https://…`). Sie stehen dann unten auf der Anmeldeseite und den Seiten zum Bestätigen und Abmelden;
  ohne Eintrag erscheint dort nichts. Neue Datenbank-Migration `0026`; vor dem Update wie gewohnt sichern.
- Betrieb: `update.sh --rollback` auf ein Abbild von vor der Kundentrennung bricht ab, sobald es mehr als einen Kunden
  gibt. Wer nach einem Rückweg im alten Abbild angelegt wurde, gehört nach dem erneuten Update zum ersten Kunden
  ([Rückweg bei mehreren Kunden](docs/deploy-anleitung.md#rollback-with-several-customers)).
- Einrichtung: `setup.sh` setzt Empfänger der Versandberichte, Prüfadressen und zusätzliche Proxys nicht mehr
  (`--report-to`, `--test-addresses`, `--trusted-proxies` werden mit Hinweis ignoriert). Gepflegt werden sie nur in der
  Verwaltung („Einstellungen“ und „Server“). Vorhandene Einträge in `.env` bleiben und gelten wie bisher.
- Betrieb: `update.sh` und `settings.sh` laufen im Swarm nie gleichzeitig (Sperre `<STACK>_deployment-lock`); ein zweiter
  Lauf bricht ab und nennt, wer die Sperre hält. Ist Docker nicht erreichbar, ändern beide nichts
  ([Betrieb](docs/BETRIEB.md#deployment-lock-swarm)).
- Anmelden geht auch mit E-Mail-Adresse und Passwort; der Passkey bleibt gleichwertig. Auf einem neuen Gerät kommt
  dabei ein Code per E-Mail, das Gerät lässt sich 90 Tage merken. Freiwillig: zweite Stufe mit Authenticator-App und
  Wiederherstellungscodes (Pflicht für ein Passwort mit Rechten über alle Kunden). „Passwort vergessen“ per Link,
  Geräteliste unter „Mein Konto“, Mail bei jeder Anmeldung von einem neuen Gerät. Notweg am Server:
  `newsletter benutzer link` und `zweistufig-aus`. Neue Datenbank-Migration `0025`; vor dem Update wie gewohnt sichern.
- Verwaltung: „Entwürfe“ und „Versände“ sind getrennte Bereiche. Unter Entwürfe schreibt, testet und gibt man frei
  (dort allein „Neuer Entwurf“); unter Versände steht nur Freigegebenes mit Empfängern, zugestellt und gescheitert, ein
  Klick öffnet den Bericht. Nach der Freigabe landet man dort. Die Vorschau steht ab 1280 px rechts neben dem Text und
  bleibt beim Scrollen sichtbar; auf dem Handy wechselt ein Umschalter oben zwischen Schreiben und Vorschau. Alte
  Links `/versaende/<id>` führen weiter zum richtigen Bereich.
- Verwaltung: Das Newsletter-Icon steht oben links überall: in der Seitenleiste statt der Buchstaben-Kachel und auf dem
  Handy auch in der Kopfleiste (vorher dort ausgeblendet).
- Newsletter-Icon: Die Verwaltung und die Anmeldeseiten des Assistenten zeigen im Browser-Tab einen offenen Umschlag mit
  Brief (bei 16 px eine vereinfachte Fassung, ab 32 px die große). Auf dem Handy-Startbildschirm erscheint er als Kachel mit
  Rand, dazu gibt es ein Web-Manifest (192 und 512 px, auch als „maskable“); Kopfzeile und Anmeldeseite der Verwaltung
  tragen das Zeichen. Die Seiten für Leserinnen und Leser bleiben ohne unser Icon. Die Inhaltsrichtlinie erlaubt dafür
  das Manifest (`manifest-src 'self'`). Quellen und Icon-Composer-Paket liegen in `frontend/icon/`.
- Beim Laden zeigt die Verwaltung Platzhalter in der Form des Inhalts (Liste, Tabelle, Formular, Kacheln, Vorschau)
  statt „Wird geladen …“; Überschrift und Navigation stehen sofort. Die Platzhalter fliegen dezent ein und pulsieren
  leise; bei „Bewegung reduzieren“ stehen sie still. Wenn die Inhalte eintreffen, springt die Seite nicht mehr: Die
  Platzhalter von Übersicht, Einstellungen und Personen haben denselben Aufbau wie der Inhalt (Beschriftungen stehen
  schon da, die Werte pulsieren), bei jeder Fensterbreite von 390 bis 1920 px; der Inhalt blendet kurz ein. Die
  Unterzeile der Einstellungen ist fest, der Kundenname steht dort als Zeile „Kunde“.
  Warnungen der Übersicht stehen unter dem Inhalt, damit sie beim Eintreffen nichts verschieben; in den Einstellungen stehen
  Name, Absender und Adresse in einer Zeile (voller Wert im Tooltip), damit die Höhe nicht von ihrer Länge abhängt.
- Swarm: Die Zahl der Instanzen ist einstellbar (`NEWSLETTER_REPLICAS`, Standard 1), und ein Node lässt sich bevorzugen
  (`NEWSLETTER_BEVORZUGTER_NODE`): Dort läuft ein eigener Dienst mit eigenem Port (`NEWSLETTER_BEVORZUGT_PORT`, Standard
  38091, Instanzen `NEWSLETTER_BEVORZUGT_REPLICAS`), der allgemeine Dienst bleibt auf den übrigen Nodes als Ersatz.
  Im Proxy zuerst der bevorzugte Port, der allgemeine nur als Ersatz (`backup`, Proxy-Beispiel). Ohne Eintrag ändert
  sich nichts. Anmeldedrosselung und Sperren zählen je Instanz und beginnen beim Wechsel auf den Ersatz neu; die Grenze
  für alle setzt der Proxy. Die Mail-Vorschau der Verwaltung liegt dafür in der Datenbank.
- `setup.sh` und `settings.sh` bieten die vorhandenen Nodes zur Auswahl an (`--preferred-node`, `--replicas`,
  `--preferred-replicas`, `--preferred-port`); `healthcheck.sh` prüft beide Dienste und meldet, wenn der Ersatz arbeitet;
  `admin.sh anlegen` geht von jedem Manager aus, auch wenn die App auf einem anderen Node läuft.
- `setup.sh` zeigt im Dialog vor dem Anlegen eine Übersicht aller Angaben; jeder Eintrag lässt sich dort ändern.
  Ein Trockenlauf zeigt vorher, was angelegt wird; schlägt die Datenbankprüfung fehl, nennt der Dialog die Ursache
  und führt zurück zur Übersicht. „Abbrechen“ legt nichts an. Eine vertippte E-Mail-Adresse oder ein leeres Passwort wird neu erfragt, statt die
  Einrichtung abzubrechen.
- Die Anmeldung in der Verwaltung hält länger: 8 Stunden ohne Nutzung (vorher 30 Minuten), höchstens 24 Stunden
  (vorher 12). Das Cookie hat eine Ablaufzeit, die Anmeldung übersteht das Schließen des Browsers und der PWA.
- Vor jeder Mail, die eine Aktion in der Verwaltung auslöst (Einladung, Link schicken, Adresse ändern, Empfänger
  hinzufügen, Test-Mails), erscheint eine Rückfrage mit Empfänger, Betreff, Absender und Gültigkeit des Links. Erst nach
  „Ja“ wird etwas angelegt oder verschickt; ein Doppelklick schickt nur eine Mail. Die Freigabe eines Versands nennt
  auf dem Knopf die Zahl der Empfänger. Die Rückfrage kommt nur, wenn wirklich eine Mail rausgeht (nicht bei „Neue
  Adresse verwerfen“, nicht bei einer Einladung, die ohnehin scheitert, nicht bei einem Empfänger, der wegen der Grenze je
  Empfänger gerade keine Bestätigungs-Mail bekommen darf), und ihr Hinweis passt zum Fall (neu, noch nicht bestätigt, abgemeldet, bereinigt).
- Versandseite: Vorschau der Mail, umschaltbar zwischen HTML und Text, in Handy- und Rechner-Breite. Sie zeigt Betreff,
  Absender und Fußzeile wie im echten Versand (Abmeldelink nur als Platzhalter), im Entwurf auch mit ungespeichertem
  Stand. Das HTML läuft in einem abgeschotteten Rahmen ohne Skripte und Formulare.
- Rechte je Newsletter: In der Verwaltung wählt jede Gruppe, für welche Newsletter ihre Rechte gelten (Vorgabe: alle).
  Bestehende Gruppen sehen weiter alle Newsletter. Wer nur einen Newsletter darf, sieht Personen, Versände und Berichte
  der anderen nicht; Zugriffe darauf gelten als „nicht gefunden“.
- Die Gruppenansicht trennt Rechte „je Newsletter“ von Rechten „für den ganzen Kunden“, zeigt die Newsletter-Auswahl immer
  (bei mehreren Newslettern) und sagt, was Mitglieder sehen. Rechte und Auswahl werden zusammen gespeichert.
- Der Assistent (MCP) nimmt bei allen Werkzeugen den Parameter `newsletter` (Kennung, Name oder Nummer) und lehnt fremde
  Newsletter ab. Eine Freigabe geht bei mehreren Newslettern nur an die Abos des jeweiligen Newsletters.

### Behoben
- Gültige `https://`-Bilder werden auch angenommen, wenn `srcset` vor `src` steht; Bilder mit `data:`-Inhalt werden
  nicht mehr wegen eines `data-src` durchgelassen. Verwaltung, Assistent und Kommandozeile melden dasselbe.
- Formular-Dialog: „Adresse für Bestätigungen“ steht direkt nach dem Namen, beide Wege heißen überall gleich, und
  Eingabefehler stehen am betroffenen Feld.
- Verwaltung: Bei „Bewegung reduzieren“ sind die Lade-Platzhalter an der Stelle der Werte wieder zu sehen.
- Sicherheit: mehrere kleine Härtungen. Bitte zeitnah aktualisieren.
- Versand: Antwortet der Postausgang unverständlich, wird die Mail nicht erneut verschickt, damit niemand sie
  doppelt bekommt.
- Ein Absendername mit E-Mail-Adresse oder `<` `>` lässt sich nicht mehr speichern. Das gilt auch beim ersten Start aus
  `NEWSLETTER_SENDER_NAME`: Er bricht dann mit einer Erklärung ab, dort gehört nur der Name hin. Vorhandene Einträge
  bleiben unverändert; „Mailserver“ und Übersicht weisen darauf hin.
- Oben in der Seitenleiste steht der Name des Kunden statt des Absendernamens.
- Seite „Mailserver“: Eine lange Absenderzeile macht sie am Handy nicht mehr breiter als den Bildschirm, und eine
  Ablehnung beim Speichern ist im Dialog ohne Scrollen zu sehen.
- Betrieb: Bricht ein Update oder Rückweg ab, bleibt in `.env` der bisherige Stand stehen. Derselbe Befehl holt es nach;
  vorher meldete er „schon aktuell“. `admin.sh` ohne `.env` sagt jetzt, was fehlt.
- Verwaltung: Bei genau einem Fall steht auf der Übersicht und nach der Freigabe die Einzahl („1 Empfänger ist …“,
  „1 Mail“).

### Wichtig beim Update
- Wer `newsletter.php` (Weg über die eigene Website) schon eingebaut hat, lädt die Datei und den Ordner
  `newsletter-sdk` neu herunter und ersetzt sie: Die Schnittstelle der Seite hat englische Namen bekommen
  (`reader_ip`, `result`, `ConfigurationException`, `RejectedException`). Links in schon verschickten Mails gelten
  weiter. Der Testschalter heißt jetzt `NEWSLETTER_LINK_CHECK_LOCAL=on`.
- Mailserver im eigenen Netz (z. B. ein Relay im selben Docker-Netz, auch ein beim ersten Start aus `SMTP_*`
  übernommener) gehen nach diesem Update nur noch, wenn der Betreiber auf der Seite „Server“ den Schalter „Mailserver
  mit privater Adresse erlauben“ einschaltet. Bis dahin wartet der Versand über sie (ohne Versuche zu verbrauchen, ohne
  Fehler; Versandseite und Übersicht nennen den Grund, für jeden wartenden Newsletter) und läuft nach dem Einschalten
  von selbst weiter. Eine Test-Mail dagegen nennt nur Grund und Weg und bittet, sie danach erneut zu senden. Das Passwort eines
  Mailservers gilt nur für sein Ziel (Server, Port, Benutzer): Ändert man eines davon, verlangt die Maske es neu.
- Abbild, Repliken, CPU/Speicher, Protokollstufe, Versandversuche, Versandtakt und Turnstile-Prüfadresse sind fest und
  werden nicht mehr aus `.env` gelesen; entsprechende Zeilen können entfallen. `settings.sh --check` weist darauf hin
  (Warnung, kein Fehler), `--unset NAME` entfernt sie.
- `settings.sh` bietet nur noch an, was nach dem ersten Start wirkt. Texte der Anmeldeseite, Farbe, alter
  Postausgang, Adressen, Website-Schlüssel und die Schalter der Seite „Server“ ändert man in der Verwaltung.
- Mit mehreren Repliken gilt eine Änderung auf der Seite „Server“ ohne Neustart überall (nach höchstens 2 Sekunden).
- `.env` ist nur noch Übernahmequelle: Texte der Anmeldeseite, Akzentfarbe, Einwilligungsversion, Rückmelde- und
  Prüfadressen sowie die Schalter Assistenten-Zugang (`NEWSLETTER_MCP_HTTP`), Foto-Quellen und zusätzliche Proxy-Netze
  übernimmt das Programm beim ersten Start in die Datenbank (Migration `0022`, einmalig, mit Marker). Danach gelten die
  Werte aus der Verwaltung („Einstellungen“, neu „Server“ für Superadmins) und Änderungen wirken ohne Neustart. Die
  alten Variablen können nach dem Update aus `.env` entfallen; das Programm meldet beim Start, welche übrig sind.
  Private Netze gelten automatisch als Proxy.
- Mehrere Newsletter, Stufe B (Datenmodell, noch unsichtbar): Migration `0021` legt `newsletters` und `abos` an; jeder
  Kunde bekommt „Newsletter 1“ mit seinen bisherigen Texten, alle Anmeldungen werden mit Nachweisen und unveränderten
  Links nach `abos` kopiert. `newsletter migrate` meldet Prüfzahlen und bricht bei Abweichung ab. Der Rückweg auf das
  vorige Abbild geht weiter (es schreibt `contacts`, das nächste Update gleicht `abos` neu ab).
- Datenbank ohne TLS: Die bisherige Vorgabe der Einrichtung (`?ssl-mode=required`) konnte das Programm nie erfüllen.
  Host, Port, Name und Benutzer stehen jetzt in `.env`, nur das Passwort im Secret `<STACK>_db_password`; `update.sh`
  stellt einen Bestand selbst um. `settings.sh` ändert die Datenbank und die übrigen Secrets. `--db-tls` entfällt.
- Einrichtung im Swarm wie bei Todolino: `setup.sh` fragt auch Port, Datenbank, Benutzer und den Namen des Secrets und
  prüft die Anmeldung, bevor es etwas anlegt (`--skip-checks`, `--db-password-secret`). `update.sh` wiederholt einen
  von Docker mit „update out of sequence“ abgelehnten Schritt und nennt sonst den nächsten Befehl.
- Neu ist der Schlüssel `NEWSLETTER_ENCRYPTION_KEY` (Swarm: Secret `<STACK>_encryption_key`, legt `update.sh` an;
  Compose: in `.env` eintragen, `openssl rand -base64 32`). Ohne ihn startet das Programm nicht.
- Der erste Start übernimmt `SMTP_*` samt Passwort, Absender und Grenzen einmalig als Standard-Mailserver (Swarm:
  `update.sh` bindet dafür `<STACK>_smtp_pass` weiter ein). Danach „Test-Mail an mich“ schicken. Secret und `SMTP_*`
  erst nach dem ersten Versand entfernen.
- Rückweg auf das vorige Abbild: Swarm `update.sh --rollback`; Compose alten Tag und
  `NEWSLETTER_MIGRATE_ON_START=aus` in `.env`. Deploy-Anleitung, „Rückweg hinter die Mailserver-Verwaltung“.

### Neu
- Die Anmeldung zur Verwaltung sieht aus wie bei thermoctl-fleet; sie geht weiter nur per Passkey. Nach 5
  Fehlversuchen ist die Anmeldung von diesem Gerät 15 Minuten gesperrt (je Konto: 50 in 24 Stunden, dann 60 Minuten);
  der Link per E-Mail geht auch dann.
- *Mein Konto*: angemeldete Geräte ansehen und abmelden, Name ändern, Anmelde-Adresse ändern (gilt nach dem Klick in
  der Mail an die neue Adresse).
- Sensible Änderungen (Personen, Rechte, Einstellungen, Mailserver, eigene Passkeys und Anmelde-Adresse, Download der
  Empfängerliste) fragen noch einmal nach dem Passkey, wenn die letzte Prüfung länger als 5 Minuten her ist.
- *Verwaltung → Empfänger*: „Adresse ändern“ (Recht „Adresse eines Empfängers ändern“). Die neue Adresse bekommt
  eine Bestätigungs-Mail; bis dahin gilt die alte. Nie bestätigte Adressen werden sofort ersetzt. Der Verlauf nennt
  alte und neue Adresse.
- *Verwaltung → Mailserver*: mehrere Mailserver mit Absender, Antwortadresse und Versandgrenzen anlegen, ändern,
  löschen, zum Standard machen und mit „Test-Mail an mich“ prüfen (Recht „Mailserver einrichten“). Das Passwort
  steht verschlüsselt in der Datenbank und wird nie angezeigt.
- Jeder Newsletter wählt seinen Mailserver (*Versände → Test und Freigabe*); Vorgabe ist der Standard.
- Grundlage für mehrere Mandanten: Tabelle `mandanten`, `mandant_id` an Kontakten, Newslettern, Gruppen, Fotos und
  Protokoll (vorerst nur Mandant 1).
- Betrieb auf Formular-Backend-Niveau: `deploy/swarm/lib.sh` gibt allen Skripten dieselbe Terminal-Oberfläche
  (whiptail/dialog, sonst Zeilenmodus; `--yes`, `--no-tui`, `--no-color` für CI). `setup.sh` fragt nur noch Adresse,
  Datenbank (Swarm) und die erste Person mit Zugang (Passwörter und Schlüssel werden erzeugt),
  `update.sh` zeigt „Was ist neu“ und fragt genau einmal.
- Compose komplett: `deploy/compose/{setup,settings,update,admin,healthcheck,backup,restore}.sh`; Beispiel für den
  TLS-Proxy in `deploy/proxy/nginx.conf.example`. `healthcheck.sh` nennt die laufende Version.
- `/health` und `/ready` melden die Programmversion.
- Compose: `update.sh` legt den fehlenden `NEWSLETTER_ENCRYPTION_KEY` selbst an; `update.sh --rollback` geht über die
  Mailserver-Umstellung zurück (`NEWSLETTER_MIGRATE_ON_START=aus`, beim nächsten Update wieder an).
- Der Mailchimp-Import nimmt das Export-ZIP direkt an (*Verwaltung → Import* und `import mailchimp --zip`);
  `UNSUB_TIME`/`CLEAN_TIME` im Feld der Angemeldeten wird abgelehnt.
- *Verwaltung → Import* zeigt nach dem Probelauf Angemeldet, Abgemeldet und Bereinigt je in den Dateien, neu und
  geändert; die ZIP-Datei ist der erste Weg, einzelne CSV-Dateien liegen zugeklappt darunter.
- Swarm-Stack `deploy/swarm/stack.yaml` mit `update.sh` (Trockenlauf, Backup, Migrationsjob, Rückweg) nach dem
  Regelwerk für Server-Projekte; Abbild `ghcr.io/magicalwig34653/newsletter-rs` für linux/amd64 und linux/arm64.
- `GET /health` (Prozess lebt) und `GET /ready` (Datenbank erreichbar, Schema auf Stand); `/healthz` bleibt als
  Alias von `/ready`.
- `newsletter migrate` spielt die Migrationen als Einmal-Job ein; `NEWSLETTER_MIGRATE_ON_START=aus` schaltet das
  Einspielen beim Start ab (im Swarm gesetzt).
- Geheimnisse aus Dateien: `DATABASE_URL_FILE` und `SMTP_PASS_FILE` (Swarm-Secrets).
- `newsletter --version` nennt Version und Commit.

### Behoben
- Neuinstallation im Swarm: Die Website-Anbindung aus den Secrets galt erst nach einem Neustart, weil das
  Programm vor der Migration startete.

### Geändert
- Import: Ohne Angabe gelten die Uhrzeiten aus der Datei jetzt überall als deutsche Zeit (bisher auf der
  Kommandozeile und beim Assistenten UTC).
- Entwürfe: Auch die Verwaltung und die Kommandozeile nehmen nur noch Bilder mit `https://`-Adresse an; eingebettete
  und `http://`-Bilder zeigen Mail-Programme nicht verlässlich.
- Abmelden per Link verwirft auch eine offene neue Anmeldung, wie das Abmelden in der Verwaltung.
- `setup.sh` fragt nur noch die Technik ab (keine Absender- und Postausgangs-Optionen mehr); Versandgrenzen und
  Absendername gelten je Mailserver statt aus `NEWSLETTER_SEND_PER_*` und `NEWSLETTER_SENDER_NAME`.
- Umgebungsdatei: `.env.example` im Wurzelordner statt `deploy/beispiel.env`; Compose liegt unter
  `deploy/compose/compose.yaml` und liest dieselbe `.env`.

## [0.1.0] – 2026-12-03

- Anmeldung mit Double-Opt-in, Abmeldung, Versand mit Drosselung, Assistent (MCP), Mailchimp-Import,
  Verwalter-Oberfläche.

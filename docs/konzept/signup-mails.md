# Konzept: Anmelde-Mails bearbeiten (Bestätigung, Willkommen, Vormerkung)

Karte DD603CB1 (HITL 20.12. 16:47). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Alle Bilder sind
Skizzen mit erfundenen Beispieldaten im Aussehen der echten Verwaltung.

Deine Frage: „Für Newsletter noch: wann kann man die Opt in Formulare und die Bestätigungs/Willkommensmails bearbeiten?“

## Kurz

- **Wann:** Die Mails in zwei Stufen. Stufe 1 (Text ändern, HTML, Vorschau, Test-Mail, Übernehmen, Standard, Willkommen
  aus) braucht etwa **8 Agentenstunden** und kann direkt nach dem neuen Entwurfs-Werkzeug (Baukarten Entwurf A und B)
  kommen. Stufe 2 (Gestalten mit Bausteinen) braucht etwa **4 Agentenstunden** und folgt dem Baukasten (Baukarte 11).
  Die **Formulare** bekommen bis zum Gestalter (Karte BEFB64DC, Priorität bleibt) nur zwei kleine Ergänzungen, etwa
  **2 Agentenstunden**. Der Gestalter selbst ist mit **16–20 Agentenstunden** geschätzt; er bekommt ein eigenes Konzept.
- **Was:** Bestätigungs-Mail, Willkommens-Mail und Vormerk-Mail sind **je Kunde, je Newsletter und je Tag** bearbeitbar:
  Betreff, Text und HTML, mit Platzhaltern. Bestätigungslink, Abmelde- bzw. Austragen-Link, Impressum und Datenschutz
  sind **fest** und lassen sich nicht entfernen.
- **Wie:** Es ist **dasselbe Werkzeug wie beim Entwurf** (Konzept 6: Gestalten, Text ändern, HTML, Vollbild,
  Handy/Rechner). Statt „Versand“ steht rechts „Diese Mail“, statt Test → Code → Freigabe heißt es **Test-Mail →
  Übernehmen**. Die Vorschau ist die Mail, wie sie beim Versand rausgeht.
- **Wo:** ein neuer Menüpunkt **„Anmelde-Mails“** unter „Formulare“. Die beiden Felder für Betreff und Text im
  Tag-Fenster entfallen; dort führt „Mail bearbeiten“ hin. So gibt es jede Mail genau einmal.
- **Assistent (MCP):** kann dasselbe; die Werkzeuge des Entwurfs gelten auch für Anmelde-Mails.

## Fragen an dich (je eine Empfehlung)

1. **Erst übernehmen, dann gültig:** Änderungen speichern sich automatisch, gelten für Leser aber erst nach einer
   Test-Mail und „Übernehmen“ (ohne Code, weil nichts an viele Personen auf einmal geht). Empfehlung: ja. Sonst bekäme
   eine Person, die sich gerade anmeldet, eine halb geschriebene Mail.
2. **Platzhalter „Name“** heißt hier der Name des Absenders (Kunde oder Newsletter). Den Namen der Person kennt das
   Programm nicht, die Anmeldeseite fragt ihn nicht ab. Empfehlung: kein Feld für den Namen der Person (Begründung im
   Abschnitt „Anmeldeseite bis zum Gestalter“).
3. **Impressum-Link im festen Fuß aller Leser-Mails**, auch im Newsletter selbst (heute fehlt er dort). Ohne
   eingetragenes Impressum wird nur gewarnt, der Versand bleibt möglich. Empfehlung: ja, ein Fuß für alle Mails an
   Leser.
4. **Zwei Stufen** (erst Text und HTML, dann Bausteine). Empfehlung: ja. So sind die Mails früher änderbar und hängen
   nicht am Baukasten.

## Was es heute gibt

| Mail | Heute | Fehlt |
|---|---|---|
| Bestätigungs-Mail Newsletter | fester Text im Programm, nur Absender und Newsletter-Name wechseln; je Formular abschaltbar | eigener Betreff und Text, HTML, Vorschau, Test |
| Willkommens-Mail | fester Text, „Thema“ aus den Einstellungen; geht immer raus, wenn bestätigt wird | eigener Text, abschalten |
| Vormerk-Mail je Tag | Betreff und Text (nur Text, bis 2.000 Zeichen) im Tag-Fenster, Platzhalter `{{tag}}` und `{{kunde}}` | HTML, Vorschau, Test, Standard je Kunde |
| Anmeldeseite | Überschrift, Einleitung, Knopf, Thema je bis 200 Zeichen, Akzentfarbe, Links zu Datenschutz und Impressum; Satz neben dem Häkchen fest | längere Einleitung; der feste Satz ist in der Verwaltung nicht zu sehen |

Alle drei Mails gehen heute nur als reiner Text raus. Danach bekommen sie wie der Newsletter HTML und Textfassung.

## Übersicht „Anmelde-Mails“ (Bild A.1)

![Bild A.1](../../target/concept-images/a-1-uebersicht-desktop-hell.png)

*Bild A.1 · Neuer Menüpunkt mit allen Anmelde-Mails des Kunden. Hier prüfen: Ist klar, welche Mail für welchen
Newsletter oder Tag gilt und welche angepasst ist?*

- **Drei Ebenen**, von allgemein zu genau:
  - **Kunde** gilt für alle seine Newsletter.
  - **Newsletter:** Eine eigene Fassung gibt es nur, wenn der Kunde mehrere Newsletter hat; sonst entfällt dieser
    Abschnitt.
  - **Tag:** „Standard für alle Tags“, dazu je Tag eine eigene Fassung.
  - Ohne eigene Fassung gilt die nächst allgemeinere. Ganz oben steht die Vorgabe des Programms.
- **Zeilen:** Je Zeile stehen Betreff, Stand („angepasst“, „aus“, „noch nicht übernommen“) mit Person und Datum sowie
  „Bearbeiten“. „Eigene Fassung“ legt eine Kopie der geltenden Mail an.
- **Ob überhaupt eine Bestätigungs-Mail rausgeht,** bleibt wie heute je Formular eingestellt (Einstellungen, Formulare,
  Tag-Fenster). Das ist eine Eigenschaft des Anmeldewegs, nicht des Textes. Es gibt keinen zweiten Schalter.
- **Rechte:** wie heute bei Tags und Anmeldeseite. Mit `newsletter.verwalten` kann man sehen und ändern. Ohne dieses
  Recht fehlt der Menüpunkt.

## Bestätigungs-Mail bearbeiten (Bild A.2)

![Bild A.2](../../target/concept-images/a-2-bestaetigung-desktop-hell.png)

*Bild A.2 · Bestätigungs-Mail in der Art „Gestalten“, der Bestätigen-Knopf ist gewählt. Hier prüfen: Ist erkennbar,
dass der Knopf und der Fuß fest sind (Schloss), alles andere frei?*

- **Kopf:** Name der Mail, Speicherstand, Geltungsbereich. Rechts stehen die Schritte **Test-Mail → Übernehmen** mit
  dem jeweils nächsten Knopf, wie die Leiste im Entwurf.
- **Mitte:** die Mail in der Gestaltung des Kunden (Akzentfarbe, Absender). Platzhalter erscheinen als blaue Marken.
- **Pflichtteile:**
  - Der Bestätigen-Knopf lässt sich verschieben und neu beschriften. Statt „Löschen“ zeigt seine Leiste ein Schloss.
    Den Link setzt das Programm je Person.
  - Der Fuß ist fest: Er sagt, warum die Mail kommt, und hat Links zu Impressum und Datenschutz. Bei der
    Vormerk-Mail kommt „Austragen“ dazu, bei der Willkommens-Mail „Abmelden“.
- **Rechts „Diese Mail“:**
  - Geltungsbereich, Platzhalter zum Einfügen und die Liste der festen Teile.
  - Absender, Spam-Einschätzung und Textfassung wie im Entwurf.
  - „Zurück auf Standard“.
- **Bausteine:** dieselben wie im Entwurf. „Zwei Spalten“ fehlt, weil es für eine kurze Mail keinen Nutzen hat.

**Platzhalter.** In der Oberfläche erscheinen sie als Marken; im HTML stehen sie in doppelten geschweiften Klammern.

| Marke | Im HTML | Wird zu |
|---|---|---|
| Absender | `{{customer}}` | Absendername des Newsletters, sonst Name des Kunden |
| Newsletter | `{{newsletter}}` | Name des Newsletters |
| Tag | `{{tag}}` | Name des Tags (nur Vormerk-Mail) |
| Gültigkeit | `{{valid_days}}` | „7 Tage“ (Gültigkeit des Bestätigungslinks) |
| Thema | `{{topic}}` | „Thema“ aus den Einstellungen (nur Willkommens-Mail) |
| Link | `{{confirm_link}}` | Bestätigungslink; Pflicht in Bestätigungs- und Vormerk-Mail |

Ein unbekannter Platzhalter wird beim Speichern abgelehnt, die Meldung nennt die möglichen. Gespeicherte Texte mit
`{{kunde}}` werden beim Update einmalig auf `{{customer}}` umgeschrieben.

## Willkommens-Mail, Test-Mail und Übernehmen (Bild A.3)

![Bild A.3](../../target/concept-images/a-3-willkommen-desktop-hell.png)

*Bild A.3 · Willkommens-Mail in der Art „Text ändern“, nach der Test-Mail. Hier prüfen: Ist klar, dass die Änderung erst
mit „Übernehmen“ für Leser gilt?*

- **Abschalten:** Der Schalter „Willkommens-Mail verschicken“ steht oben in „Diese Mail“. Er wirkt sofort, auch ohne
  Test-Mail, weil keine Mail entsteht. Er lässt sich je Kunde und je Newsletter setzen (Bild A.1, „Konzerte“).
- **Test-Mail an mich:**
  - Die Test-Mail geht an die Adresse der angemeldeten Person und zeigt genau die Mail, wie sie Leser bekämen, mit
    Beispielwerten.
  - Die Links darin führen auf eine Seite „Das war eine Test-Mail“ und melden niemanden an oder ab.
- **Übernehmen** ist erst nach einer Test-Mail des aktuellen Stands möglich. Danach gilt die neue Fassung für alle
  folgenden Anmeldungen.
  - Schon verschickte Mails bleiben, wie sie sind.
  - Wer noch einen offenen Bestätigungslink hat, für den gilt der Link weiter.
- **Fassungen:** Wie im Entwurf bleiben die letzten 30 übernommenen Fassungen unter „Frühere Fassungen“.

## HTML und fehlende Pflichtteile (Bild A.4)

![Bild A.4](../../target/concept-images/a-4-html-ohne-link-desktop-hell.png)

*Bild A.4 · HTML ohne Bestätigungslink. Hier prüfen: Sagt die Meldung, was fehlt, wie man es behebt und was bis dahin
gilt?*

- Fehlt im HTML der Platzhalter für den Bestätigungslink, sind Test-Mail und Übernehmen gesperrt. Die Meldung zeigt,
  wie der Link aussehen muss. Bis dahin gilt weiter die bisher übernommene Fassung.
- Den festen Fuß setzt das Programm immer selbst unter das HTML. Er ist im Code-Feld nur als Hinweis zu sehen und kann
  dort nicht entfernt werden.
- Wie im Entwurf: Wer eine Baukasten-Mail im HTML ändert, macht daraus eingefügtes HTML. Vorher fragt die Seite nach.

## Zurück auf Standard (Bild A.5)

![Bild A.5](../../target/concept-images/a-5-standard-desktop-hell.png)

*Bild A.5 · Rückfrage vor „Zurück auf Standard“. Hier prüfen: Ist klar, ab wann die Vorgabe gilt und dass die eigene
Fassung zurückzuholen ist?*

- Gilt sofort, nach der Rückfrage. Die Vorgabe ist geprüft, eine Test-Mail ist dafür nicht nötig.
- Die bisherige Fassung bleibt unter „Frühere Fassungen“.
- Eigene Fassungen genauerer Ebenen (ein Newsletter, ein Tag) bleiben. Die Rückfrage nennt sie.

## Tag-Fenster (Bild A.7)

![Bild A.7](../../target/concept-images/a-7-tag-desktop-hell.png)

*Bild A.7 · Tag-Fenster: Statt zweier Textfelder führt „Mail bearbeiten“ zur Mail. Hier prüfen: Findet man die Mail des
Tags so ohne Umweg?*

- Die Felder „Betreff“ und „Text der Bestätigungs-Mail“ entfallen.
- Bestehende Texte übernimmt das Update als eigene Fassung des Tags, ohne Änderung am Wortlaut. Nach dem Update sieht
  die Mail darum gleich aus, nur mit HTML-Fassung und festem Fuß.
- Der Formular-Dialog (Formulare) zeigt dieselbe Zeile mit „Mail bearbeiten“.

## Anmeldeseite bis zum Gestalter (Bild A.6)

![Bild A.6](../../target/concept-images/a-6-einstellungen-desktop-hell.png)

*Bild A.6 · Einstellungen, Anmeldeseite: längere Einleitung, Satz neben dem Häkchen sichtbar, Weg zu den Mails. Hier
prüfen: Reicht das bis zum Formular-Gestalter?*

Die Anmeldeseite braucht bis zum Gestalter (BEFB64DC, Priorität unverändert) nur zwei kleine Ergänzungen:

1. **Einleitung bis 1.000 Zeichen mit Absätzen** (heute 200). Dann passen ein Satz zum Inhalt und ein Satz zum
   Datenschutz.
2. **Satz neben dem Häkchen in den Einstellungen anzeigen**, mit Fassung und Datum, nur zum Lesen. Heute steht er nur
   auf der Seite selbst.

**Bewusst nicht vorgezogen:**
- **Eigener Satz neben dem Häkchen.** Er ist der Nachweis der Einwilligung; ein änderbarer Satz braucht eine
  Fassungsverwaltung, und die gehört zum Gestalter.
- **Ein Feld „Name“.** Die Bestätigungs-Mail geht an eine noch nicht geprüfte Adresse. Mit einem Namensfeld könnte jeder
  beliebigen Text in eine Mail an fremde Adressen schreiben. Außerdem gilt: nur so viele Daten wie nötig.
- **Weitere Felder, eigene Gestaltung und mehrere Formulare je Newsletter:** gehören zum Gestalter.

## Zustände

| Zustand | Verhalten |
|---|---|
| Vorgabe, nie angepasst | Zeile „Vorgabe des Programms“; „Bearbeiten“ öffnet die Vorgabe, die erste Änderung legt die eigene Fassung an |
| Geändert, nicht übernommen | Zeile und Kopf: „Änderung … noch nicht übernommen“; Leser bekommen weiter die übernommene Fassung |
| Pflichtteil fehlt (nur HTML) | rote Meldung mit Behebung, Test-Mail und Übernehmen gesperrt (Bild A.4) |
| Unbekannter Platzhalter | Meldung am Text mit den möglichen Platzhaltern; nichts wird gespeichert, bis er korrigiert ist |
| Impressum nicht eingetragen | Hinweis in „Diese Mail“ mit Link zu den Einstellungen; Fuß ohne den Link, Versand möglich |
| Willkommens-Mail aus | Zeile „aus“; im Editor bleibt der Text änderbar, Hinweis „wird nicht verschickt“ |
| Bestätigungs-Mail im Formular aus | Mail bleibt bearbeitbar; Hinweis „Diese Mail geht gerade bei keinem Formular raus“ mit Link |
| Keine Tags | Abschnitt „Vormerkungen“ zeigt nur „Standard für alle Tags“ und den Satz „Tags legen Sie unter Tags an“ |
| Laden | Platzhalter in Form der Zeilen bzw. von Kopf, Leiste und Mail |
| Nicht gespeichert | wie im Entwurf (Konzept 6, Bild 6.6): Änderung bleibt, Test-Mail und Übernehmen gesperrt |
| Gleichzeitig geändert | wie im Entwurf: Name und Zeit, „Neu laden“ oder „Meine Fassung behalten“ |
| Handy | eine Spalte, Leiste Gestalten · Text · HTML · Vorschau, „Diese Mail“ unter der Mail (Bild A.2 Handy) |

## Assistent und MCP

Jede Funktion gibt es einmal in der Oberfläche und einmal im MCP. Wo das Entwurfs-Werkzeug schon ein MCP-Werkzeug hat,
gilt es auch für Anmelde-Mails. Es gibt kein zweites.

| Werkzeug | Neu oder erweitert | Was |
|---|---|---|
| `signup_mails` | neu | Liste wie Bild A.1: Art, Ebene, Stand, an/aus, Betreff |
| `draft_read`, `draft_text_replace`, `entwurf_speichern` (`blocks`/`html`) | erweitert | nehmen statt einer Entwurfs-Kennung auch eine Anmelde-Mail (`signup_mail: {kind, newsletter?, tag?}`); Speichern legt nur den Stand an, der noch übernommen werden muss |
| `signup_mail_test` | neu | Test-Mail an die Adresse der angemeldeten Person |
| `signup_mail_publish` | neu | Übernehmen; nur nach Test-Mail des aktuellen Stands |
| `signup_mail_reset` | neu | Zurück auf Standard, verlangt `confirm` |
| `signup_mail_welcome` | neu | Willkommens-Mail an/aus je Kunde oder Newsletter |
| `tag_speichern` | geändert | nimmt keinen Mail-Betreff und -Text mehr; alte Aufrufe damit bekommen eine Meldung mit dem neuen Weg |

Rechte: Der Assistent braucht wie bei Tags `assistent.versenden` **und** `newsletter.verwalten`.

## Technik in einem Satz je Punkt

- **Speicher:**
  - Neue Tabelle `signup_mail_templates` mit Kunde, optional Newsletter oder Tag, Art (`confirm`, `welcome`,
    `preregistration_confirm`), Betreff, Bausteinen oder HTML, Textfassung, an/aus sowie übernommener und offener
    Stand.
  - Die Fassungen liegen in derselben Fassungstabelle wie beim Entwurf.
  - Die Migration fügt nur hinzu. `tags.mail_betreff` und `tags.mail_text` werden kopiert und bleiben für den Rückweg
    stehen.
- **Eine Stelle zum Bauen:**
  - `signup_mail` erzeugt Vorschau, Test-Mail und echte Mail aus derselben Funktion.
  - Sie ersetzt `confirm_mail`, `welcome_mail` und `vormerk_mail` in `src/mailer.rs`. Die bisherigen Texte werden
    die Vorgaben des Programms. So bleibt kein toter Pfad.
  - HTML und Textfassung entstehen über `mail_blocks` aus Konzept 6.
- **Fester Fuß:**
  - Eine Funktion für alle Leser-Mails, aufgebaut wie `reader_footer` heute.
  - Darin stehen Grund, Abmelden bzw. Austragen und die Links zu Impressum und Datenschutz.
  - `List-Unsubscribe` bleibt, wo es heute steht.
- **Test-Links:** Test-Mails tragen einen eigenen Token, den nur die Seite „Das war eine Test-Mail“ annimmt.
- **Tests:**
  - E2E gegen Mailpit je Art und Ebene: Die geänderte Mail kommt an, Pflichtlinks sind enthalten und wirken.
  - Die Test-Mail meldet niemanden an.
  - Bei „Willkommen aus“ geht keine Mail raus.
  - „Zurück auf Standard“ wirkt.
  - Browser-Test für Bild A.1–A.7, hell und dunkel, Handy und Rechner.

## Bauaufwand und Reihenfolge

| Stufe | Inhalt | Agentenstunden | Hängt an |
|---|---|---|---|
| 1 | Tabelle, eine Funktion für alle drei Mails samt Vorgaben, fester Fuß mit Impressum, Seite „Anmelde-Mails“, Text ändern und HTML, Vorschau, Test-Mail, Übernehmen, Zurück auf Standard, Willkommen aus, Tag-Fenster, MCP, E2E | ca. 8 | Entwurf A und B (Baukarten 2 und 5) |
| 2 | Gestalten mit Bausteinen, Bestätigen-Knopf als fester Baustein, Vorgaben als Bausteine | ca. 4 | Baukasten (Baukarte 11) |
| F | Anmeldeseite: Einleitung bis 1.000 Zeichen, Satz neben dem Häkchen sichtbar | ca. 2 | nichts, jederzeit |
| G | Formular-Gestalter (BEFB64DC): eigene Felder, eigener Einwilligungssatz mit Fassungen, Gestaltung | ca. 16–20, eigenes Konzept | Stufe 2 |

**Bauaufwand gesamt** in Agentenstunden:

- Anmelde-Mails: etwa **12** (8 + 4).
- Kleine Formular-Ergänzungen: etwa **2**.
- Formular-Gestalter: etwa **16–20**.

Wann das fertig ist, hängt an den Plätzen. Stufe F kann sofort laufen. Stufe 1 folgt etwa einen Arbeitstag nach Entwurf
A und B. Stufe 2 folgt etwa einen halben Tag nach dem Baukasten.

## Nicht dabei

- Keine Mail an Leser ohne festen Fuß, keine abschaltbare Bestätigungs-Mail über diesen Weg (das bleibt je Formular).
- Die Mail „neuer Abmelde-Link auf Anfrage“ bleibt fest; sie ist eine reine Sicherheitsmail.
- Keine Öffnungs- oder Klickzählung, keine Platzhalter mit persönlichen Daten.

## Alle Ansichten: Rechner und Handy, hell und dunkel

| Ansicht | Rechner hell | Rechner dunkel | Handy hell | Handy dunkel |
|---|---|---|---|---|
| A.1 Übersicht | ![](../../target/concept-images/a-1-uebersicht-desktop-hell.png) | ![](../../target/concept-images/a-1-uebersicht-desktop-dunkel.png) | ![](../../target/concept-images/a-1-uebersicht-phone-hell.png) | ![](../../target/concept-images/a-1-uebersicht-phone-dunkel.png) |
| A.2 Bestätigung | ![](../../target/concept-images/a-2-bestaetigung-desktop-hell.png) | ![](../../target/concept-images/a-2-bestaetigung-desktop-dunkel.png) | ![](../../target/concept-images/a-2-bestaetigung-phone-hell.png) | ![](../../target/concept-images/a-2-bestaetigung-phone-dunkel.png) |
| A.3 Willkommen | ![](../../target/concept-images/a-3-willkommen-desktop-hell.png) | ![](../../target/concept-images/a-3-willkommen-desktop-dunkel.png) | ![](../../target/concept-images/a-3-willkommen-phone-hell.png) | ![](../../target/concept-images/a-3-willkommen-phone-dunkel.png) |
| A.4 HTML (nur Rechner) | ![](../../target/concept-images/a-4-html-ohne-link-desktop-hell.png) | ![](../../target/concept-images/a-4-html-ohne-link-desktop-dunkel.png) | | |
| A.5 Standard | ![](../../target/concept-images/a-5-standard-desktop-hell.png) | ![](../../target/concept-images/a-5-standard-desktop-dunkel.png) | ![](../../target/concept-images/a-5-standard-phone-hell.png) | ![](../../target/concept-images/a-5-standard-phone-dunkel.png) |
| A.6 Anmeldeseite | ![](../../target/concept-images/a-6-einstellungen-desktop-hell.png) | ![](../../target/concept-images/a-6-einstellungen-desktop-dunkel.png) | ![](../../target/concept-images/a-6-einstellungen-phone-hell.png) | ![](../../target/concept-images/a-6-einstellungen-phone-dunkel.png) |
| A.7 Tag-Fenster | ![](../../target/concept-images/a-7-tag-desktop-hell.png) | ![](../../target/concept-images/a-7-tag-desktop-dunkel.png) | ![](../../target/concept-images/a-7-tag-phone-hell.png) | ![](../../target/concept-images/a-7-tag-phone-dunkel.png) |

<style>img { max-height: 112mm; } td img { max-height: 62mm; } table:last-of-type th:first-child, table:last-of-type td:first-child { width: 16%; }</style>

# HIG-Prüfung der Verwaltung (Karte FF25E07D, 22.12.2026)

Geprüft: Verwaltungsseiten auf Handy (390 × 844), Tablet (820 × 1180) und Rechner (1440 × 900), hell und dunkel, leer,
voll, ladend und mit Fehler; lokal mit Mailpit und `example.test`. Bilder liegen an der Karte, nicht im Repo.

## Befunde nach Schwere

### Mittel, behoben
| Nr. | Seite | Befund | Behebung |
|---|---|---|---|
| M1 | alle mit Ladefehler | Meldung „Das hat nicht geklappt.“ sagt nicht, was schiefging | „Das konnte nicht geladen werden.“ |
| M7 | Vorschau (Entwurf, Seiten an Leser), Bild wählen, Text ändern, Frühere Fassungen | Bei Ladefehler weiter „Das hat nicht geklappt“, „Erneut versuchen“ teils nur als kleiner Textlink | dieselbe Ladefehler-Meldung mit Knopf wie überall |
| M2 | Mein Konto | Bei Ladefehler zwei Kästen nur mit Überschrift | Kästen erscheinen dann nicht |
| M3 | alle außer Editor, Menü, Dialoge (Handy, Tablet) | Knöpfe, Felder, Reiter 28–40 px hoch, auch „Anderem Newsletter zuweisen“ (36 px) | mindestens 44 px bei Touch |
| M4 | Formulare (Handy) | „Einbau und Test“ ragt über den Knopf hinaus (durch die erste Fassung von M3 entstanden) | Knopf wird wieder so breit wie seine Beschriftung |
| M5 | Formulare (Tablet) | Vier Knöpfe drücken Name und Beschreibung in eine schmale Spalte, Namen brechen mitten im Wort | Knöpfe unter dem Text (bis 1279 px) |
| M6 | Tags (Tablet) | Zuweisen-Knopf dreizeilig, Zeilen etwa 130 px hoch | Karten statt Tabelle (bis 1023 px) |

### Klein, behoben
| Nr. | Seite | Befund | Behebung |
|---|---|---|---|
| K1 | Empfänger | Ohne einen Empfänger steht „Keine Empfänger für diese Auswahl.“ | „Noch keine Empfänger.“ |
| K2 | Ein Empfänger (Handy) | Adresse bricht mitten in der Domain um | Umbruch vor dem @ |
| K3 | Entwürfe (Handy), Vorlagen (alle Größen) | Langer Betreff abgeschnitten | ganz sichtbar |
| K4 | Protokoll | Kürzel „S(“ für „Server (Befehlszeile)“ | nur Buchstaben |

### Sichtbare Umbauten, von Lino angenommen und am Handy (unter 640 px) umgesetzt (23./24.12.)
| Nr. | Seite | Befund | Umbau |
|---|---|---|---|
| U1 | Formulare, Tags | „Anderem Newsletter zuweisen“ steht auf jeder Zeile, auf dem Handy 3–4 Knöpfe je Eintrag; bei „Formulare“ sind es vier Knopfreihen je Karte | in „Bearbeiten“ verschieben |
| U2 | Personen & Rechte › Rollen (Handy) | alle Häkchen aller Rollen offen, sehr lange Seite | Rollen zugeklappt, je Rolle aufklappen |

U3 („Tags-Tabelle über die volle Breite“) ist zurückgezogen: Am Rechner (1440 px) ist die Tabelle 880 von etwa 1095 px
breit, nicht halb so breit; 880 px sind die gewollte, getestete Höchstbreite.

### Nur notiert: Editor (Karten 7A0B5C05, BDCDE5EA)
- Werkzeugleiste (Rückgängig, Wiederholen, Handy/Rechner, Ansichten) 32 px hoch, auf dem Handy auf drei Zeilen verteilt.
- Dieselbe Leiste in „Mails an Leser“ (Detailseite): durch die 44-px-Regel 44 px hoch, Rückgängig, Wiederholen, Handy und
  Rechner aber nur 32 px breit. Nicht geändert (Editor).
- „Neuer Entwurf“ (Handy, Tablet): Die Tag-Liste steht vor dem Editor und schiebt ihn bei vielen Tags weit nach unten.

### Nur notiert: Menü (Karte BB05585F, Stand 23.12.)
- Gegliedert in „Adressen“, „E-Mails“ und „Verwaltung“. Einträge 40 px hoch; auf dem Handy sind nicht alle ohne Scrollen
  zu sehen.

### Kleinigkeiten ohne Änderung
- Textlinks (Adresse der Anmeldeseite, „Passwort vergessen?“) sind als Fingerziel klein.
- Ein Empfänger, ein Versand, eine Person, ein Bild unter „Medien“: Bei einem Ladefehler fehlt die Seitenüberschrift.

### Nebenbefund: Sprünge beim Laden (nicht behoben, auch ohne diese Änderungen)
Handy 390 px mit vielen Testdaten: Auf „Empfänger“ rückt die erste Karte beim Eintreffen der Daten um 32 px, in der
Mail-Vorschau sind es 20 px (Grenze der Sprungprüfung: 6 px).

## Nachprüfung im neuen Aussehen (Karte 68614D67, 24.12.)
M1–M6, K1, K2, K4, U1 und U2 gelten unverändert (Browsertest „HIG findings“ in `e2e/layout.mjs`). K3 war bei den
Umschlägen unter „Entwürfe“ und „Versände“ zurückgekehrt (Betreff nach zwei Zeilen abgeschnitten): behoben, der Umschlag
wächst mit. Die nur notierten Punkte oben (Editor, Menü, Textlinks, Sprünge beim Laden) sind nicht Teil dieser Karte.

Aus der Abnahme nachgezogen: Leere Kästchen waren kaum zu sehen (1,43 : 1 hell, 2,42 : 1 dunkel), der Rand folgt jetzt
der Vorlage (80 % Grau, 1,5 px, mindestens 3 : 1). Der gesperrte Auswahlknopf in „Formular bearbeiten“ war auf 2 px
geschrumpft und behält jetzt seine 13 px.

## Nicht geprüft
Dialoge und Assistenten (Formular einrichten, Person anlegen, Einladung); die 44-px-Regel gilt für sie auch nicht.
Seiten für Leser, echte Geräte.

Nachgeprüft am 23.12. ohne neue Befunde: Detailseite von „Medien“, „Mails an Leser“ (Liste und Detail) und Vorlagen mit
Inhalt auf allen drei Größen, hell und dunkel, voll und mit Ladefehler; Vorlagen und Medien auch leer.

## Strenge Prüfung aller Laborglas-Seiten (Karte 84A94CEE, 24.12.2026)

Zweite Session, nicht die bauende. Stand: 1.0.0-Zweig; lokale Testdaten (`example.test`, Mailpit) in der CI.
Je Seite Handy (390 × 844), Tablet (820 × 1180) und Rechner (1440 × 900), hell und dunkel, voll; dazu leer (vor den
Testdaten), ladend und Ladefehler. Alle Prüfbilder stammen aus einem Lauf von `make release-images` (in der CI) auf dem ausgelieferten Code: jede Seite,
die Dialoge und Reiter im Fenster des Geräts, das geöffnete Menü, leer, ladend und Ladefehler, dazu Menü und Anmeldung
mit einem breiten eigenen Logo (`menu-wide-logo-*`, `sign-in-wide-logo-*`). Der Browsertest
`e2e/layout.mjs` misst zugleich Zielgrößen, Ladefehler und Dialogknöpfe.

Ladefehler je Ansicht (Dateiname `failed-<Name>-<Gerät>-<Farbe>.png`):

| Ansicht | Name |
|---|---|
| Übersicht; Diagramme; Versände vergleichen | `overview`, `overview-charts`, `compare-sends` |
| Empfänger; Filter; Ein Empfänger; Tag setzen; Wieder anmelden | `recipients`, `filters`, `recipient`, `tag-assign`, `resubscribe` |
| Tags; Formulare; Anderem Newsletter zuweisen | `tags`, `forms`, `assign` |
| Entwürfe; Aus Vorlage; Neuer Entwurf; Entwurf | `drafts`, `pick-template`, `draft-new`, `draft` |
| Im Entwurf: Vorschau, Spam-Einschätzung, Frühere Fassungen, Text ändern, In Bausteine umwandeln | `preview`, `spam-check`, `versions`, `text-edit`, `convert` |
| Versände; Ein Versand; Vorlagen; Medien; Ein Bild; Bild wählen | `campaigns`, `campaign`, `templates`, `media`, `medium`, `pick-image` |
| Mails an Leser: Liste, eine Mail, Vorschau | `reader-mails`, `reader-mail`, `reader-preview` |
| Absender; Ein Absender; Mailserver | `senders`, `sender`, `mail-servers` |
| Personen; Rollen; Eine Person; Protokoll | `people`, `roles`, `person`, `audit-log` |
| Newsletter; Endgültig löschen; Server; Schutz vor Bots; Mein Konto | `newsletters`, `newsletter-remove`, `server`, `bot-protection`, `account` |
| Einstellungen: Übersicht, Branding, Anmeldung, Versand, Kontakt, Zuweisen, Aussehen | `settings`, `settings-branding`, `settings-signup`, `settings-sending`, `settings-contact`, `settings-assign`, `admin-appearance` |
| Vor der Anmeldung: Verwaltung nicht erreichbar, Einrichtungs-Link, Adress-Link | `session`, `setup`, `address` |

„Import“ lädt beim Öffnen nichts und hat deshalb keinen Ladefehler. Die Übersicht der Einstellungen lädt am Handy
nichts (nur die Liste der Bereiche), `failed-settings` gibt es daher nur für Tablet und Rechner.
Nicht geprüft: Zustand „ohne Recht“, Warndialoge, Leserseiten, echte Geräte.

### Seiten

| Seite | Handy | Rechner | hell | dunkel | Fund und Behebung |
|---|---|---|---|---|---|
| Übersicht | ja | ja | ja | ja | ohne Befund |
| Empfänger | ja | ja | ja | ja | leere Liste nannte keinen nächsten Schritt: behoben |
| Ein Empfänger | ja | ja | ja | ja | Ladefehler ohne Überschrift; Zurück-Link nur 20 px hoch: behoben |
| Tags | ja | ja | ja | ja | ohne Befund |
| Formulare | ja | ja | ja | ja | in jeder Zeile ein oranger Knopf: behoben |
| Import | ja | ja | ja | ja | „Einzelne CSV-Dateien wählen“ 20 px hoch: behoben |
| Entwürfe | ja | ja | ja | ja | ohne Befund |
| Neuer Entwurf | ja | ja | ja | ja | zwei Hauptknöpfe: behoben |
| Entwurf | ja | ja | ja | ja | Ladefehler ohne Überschrift: behoben |
| Versände | ja | ja | ja | ja | ohne Befund |
| Ein Versand | ja | ja | ja | ja | Ladefehler ohne Überschrift; Zurück-Link: behoben |
| Vorlagen | ja | ja | ja | ja | ohne Befund |
| Medien | ja | ja | ja | ja | ohne Befund |
| Ein Bild | ja | ja | ja | ja | Ladefehler ohne Überschrift; Zurück-Link: behoben |
| Mails an Leser (Liste) | ja | ja | ja | ja | ohne Befund |
| Mail an Leser (Bestätigungs-Mail, Anmeldeseite) | ja | ja | ja | ja | ohne Befund |
| Absender | ja | ja | ja | ja | „DNS-Einträge“ orange je Zeile: behoben |
| Ein Absender | ja | ja | ja | ja | Ladefehler ohne Überschrift; Zurück-Link: behoben |
| Personen & Rechte: Personen | ja | ja | ja | ja | Reiter am Handy 32 px hoch: behoben |
| Personen & Rechte: Rollen | ja | ja | ja | ja | Reiter wie oben: behoben |
| Eine Person | ja | ja | ja | ja | Ladefehler ohne Überschrift; Zurück-Link: behoben |
| Mailserver | ja | ja | ja | ja | ohne Befund |
| Newsletter | ja | ja | ja | ja | ohne Befund |
| Server | ja | ja | ja | ja | ohne Befund |
| Protokoll | ja | ja | ja | ja | ohne Befund |
| Schutz vor Bots | ja | ja | ja | ja | Ladefehler mit abweichendem „Erneut versuchen“: behoben |
| Einstellungen: Übersicht, Branding, Anmeldung, Versand, Kontakt, Zuweisen, Aussehen | ja | ja | ja | ja | Bei Ladefehler „Für den Newsletter „…““: behoben |
| Mein Konto | ja | ja | ja | ja | ohne Befund |
| Menü (Handy, Tablet) | ja | ja | ja | ja | ohne neuen Befund |
| Einrichtung (erster Passkey) | ja | ja | ja | ja | Schrift 10 px: behoben |
| Anmeldung | ja | ja | ja | ja | Schrift 10 px: behoben |
| Assistent: verbinden und anmelden | ja | ja | ja | ja | ohne Befund |
| Dialog „Neues Formular“, „Formular bearbeiten“ | ja | ja | ja | ja | Abbrechen und Anlegen erst nach Scrollen erreichbar: behoben, Fußzeile steht fest; „Löschen“ am Handy abgesetzt |
| Dialog „Code für ein Formular“ | ja | ja | ja | ja | ein Techniktext am Stück: behoben (vier Schritte, Technik zugeklappt) |
| Dialog „Absender anlegen“, „Absender bearbeiten“ | ja | ja | ja | ja | ohne Befund |
| Dialog „Mailserver anlegen“, „Mailserver bearbeiten“ | ja | ja | ja | ja | ohne Befund |
| Dialog „Person anlegen“ | ja | ja | ja | ja | ohne Befund |
| Dialog „Bild wählen“ (Aussehen der Verwaltung) | ja | ja | ja | ja | rot „Beschreibung fehlt“ unter jedem Bild, obwohl es für die Wahl keine Rolle spielt: behoben |
| Menü und Anmeldung mit breitem eigenem Logo | ja | ja | ja | ja | ohne Befund |
| Schutz vor Bots: Reiter Formulare, Empfindlichkeit, Adressen | ja | ja | ja | ja | ohne Befund |
| Versände vergleichen | ja | ja | ja | ja | am Handy unlesbare Tabelle mit denselben Zahlen: entfernt; Betreffzeilen brechen um |
| Aussehen der Verwaltung: Ladefehler | ja | ja | ja | ja | Fehler verschluckt, leere Felder speicherbar: behoben |
| Passwort vergessen, Passwort einrichten | ja | ja | ja | ja | Textlink mit kleinem Ziel: behoben |

### Offen (Schönheitsfehler, nicht geändert)

- Editor-Werkzeugleiste 32 px und Menüeinträge 40 px: über dem Mindestmaß, unter den empfohlenen 44 px.
- Gewählte Auswahlkarte: im Formular-Dialog orange, im Absender-Dialog schwarz bzw. weiß.
- Einstellungen am Handy: Überschrift der Seite und der Karte lauten gleich.
- Zwei Schreibweisen des Zurück-Links; „Als CSV“ im Protokoll ist eckig.
- Tag-Knöpfe stehen untereinander; beim Laden fehlt der Hauptknopf.

### HIG-Prüfung H1–H58

| Nr. | Ergebnis | Anmerkung |
|---|---|---|
| H1 | erfüllt |  |
| H2 | erfüllt | Handy, Tablet, Rechner; Dialogknöpfe fest unten; Querformat am Handy nicht geprüft |
| H3 | nicht prüfbar | kein echtes Gerät |
| H4 | erfüllt | untere Leiste mit vier Zielen |
| H5 | erfüllt | mehrspaltig auf dem Tablet |
| H6 | erfüllt | Seitenleiste, Spalten; Kürzel im Editor |
| H7 | erfüllt |  |
| H8 | erfüllt | angeschnittene Karten zeigen den Rest; Versandvergleich ohne Scrollfläche in der Scrollfläche am Handy |
| H9 | erfüllt | hell und dunkel angesehen |
| H10 | Abweichung | eigener Eintrag „Darstellung“, Folgt ohne Wahl dem System; Bestand, nicht geändert |
| H11 | erfüllt | Farb-Tokens; Mailvorschau bleibt weiß (so kommt die Mail an) |
| H12 | erfüllt | gemessen auf allen Bildern, kein Fund |
| H13 | teilweise | Orange nur Hauptaktion, aktueller Bereich, Zahlen, Diagramm; Ausnahme: gewählte Auswahlkarte (siehe offen) |
| H14 | erfüllt | Status mit Text oder Punkt und Text |
| H15 | erfüllt | Milchglas nur für Kopf- und Fußleiste |
| H16 | erfüllt | nach Anhebung der 10-px-Zeilen; gemessen |
| H17 | erfüllt |  |
| H18 | nicht geprüft | 200 % Zoom nicht gefahren |
| H19 | erfüllt | ein Symbolsatz; keine unbenannten Elemente gemessen |
| H20 | erfüllt | SVG und doppelte Auflösung |
| H21 | erfüllt | Textlinks, Zurück-Links und Aufklapper mit größerer Trefferfläche; Browsertest misst 25 Seiten am Handy |
| H22 | nicht geprüft | gedrückter Zustand ist auf Standbildern nicht zu sehen; Bausteine unverändert |
| H23 | erfüllt | nach Behebung; Browsertest hält es fest |
| H24 | erfüllt |  |
| H25 | teilweise | Namen gemessen; VoiceOver nicht gefahren |
| H26 | nicht geprüft | Tastaturdurchlauf nicht gefahren |
| H27 | erfüllt | nichts Wichtiges nur beim Überfahren |
| H28 | erfüllt | Schalter mit „An“ |
| H29 | erfüllt | höchstens vier Teile |
| H30 | erfüllt | kurze Titel, Zurück oben links |
| H31 | erfüllt | untere Leiste nur Navigation |
| H32 | erfüllt | zwei Ebenen, einklappbar, aktuelle Stelle markiert |
| H33 | erfüllt | Menü am Handy scrollt (Karte BB05585F) |
| H34 | erfüllt | Versandvergleich: jede Zahl einmal |
| H35 | erfüllt | „Teil der Adresse“ |
| H36 | erfüllt | beschriftet, Zahlen daneben |
| H37 | erfüllt | Anlegen- und Bearbeiten-Dialoge angesehen, Schließen oben rechts; Rückfrage beim Verwerfen nicht durchgespielt |
| H38 | erfüllt | ein Blatt, Schließen an gewohnter Stelle |
| H39 | nicht geprüft | Warndialoge nicht geöffnet |
| H40 | erfüllt | „Löschen“ im Formular-Dialog am Handy abgesetzt und zuletzt; sonst keine Aktionsmenüs |
| H41 | N/A | keine Popover auf den geprüften Ansichten |
| H42 | erfüllt |  |
| H43 | erfüllt | Felder beschriftet |
| H44 | erfüllt | Editor mit Rückgängig und Fassungen (nicht neu geprüft) |
| H45 | erfüllt | nach Ergänzung bei Empfängern |
| H46 | erfüllt | Platzhalter auf allen Seiten |
| H47 | erfüllt | Fortschritt beim Versand |
| H48 | erfüllt | 60 Empfänger, 25 Tags, lange Betreffzeilen |
| H49 | erfüllt | Meldung mit „Erneut versuchen“, auch bei „Aussehen der Verwaltung“ |
| H50 | erfüllt | Gründe an gesperrten Knöpfen |
| H51 | nicht geprüft | Bewegung auf Standbildern nicht zu sehen |
| H52 | erfüllt |  |
| H53 | erfüllt | DNS-Begriffe sind erklärt; Einbau des Formulars in Schritten, Fachwörter zugeklappt |
| H54 | erfüllt |  |
| H55 | erfüllt | Hinweise im Zusammenhang |
| H56 | N/A | Verwaltung eines Betreibers, Konten legt die Verwaltung an |
| H57 | erfüllt |  |
| H58 | N/A | keine Berechtigungen nötig |

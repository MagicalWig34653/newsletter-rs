# HIG review of the administration (card FF25E07D, 22.12.2026)

Checked: administration pages on phone (390 × 844), tablet (820 × 1180) and desktop (1440 × 900), light and dark, empty,
full, loading and with an error; locally with Mailpit and `example.test`. Images are attached to the card, not in the repo.

## Findings by severity

### Medium, fixed
| No. | Page | Finding | Fix |
|---|---|---|---|
| M1 | all with a load error | Message „Das hat nicht geklappt.“ does not say what went wrong | „Das konnte nicht geladen werden.“ |
| M7 | preview (draft, reader pages), pick image, edit text, earlier versions | On a load error still „Das hat nicht geklappt“, „Erneut versuchen“ partly only a small text link | the same load error message with a button as everywhere |
| M2 | Mein Konto | On a load error two boxes with a heading only | boxes then do not appear |
| M3 | all except editor, menu, dialogs (phone, tablet) | Buttons, fields, tabs 28–40 px high, also „Anderem Newsletter zuweisen“ (36 px) | at least 44 px for touch |
| M4 | Formulare (phone) | „Einbau und Test“ sticks out beyond the button (caused by the first version of M3) | button is again as wide as its label |
| M5 | Formulare (tablet) | Four buttons squeeze name and description into a narrow column, names break mid-word | buttons below the text (up to 1279 px) |
| M6 | Tags (tablet) | Assign button on three lines, rows about 130 px high | cards instead of table (up to 1023 px) |

### Small, fixed
| No. | Page | Finding | Fix |
|---|---|---|---|
| K1 | Empfänger | Without a single recipient it says „Keine Empfänger für diese Auswahl.“ | „Noch keine Empfänger.“ |
| K2 | One recipient (phone) | Address wraps in the middle of the domain | wrap before the @ |
| K3 | Entwürfe (phone), Vorlagen (all sizes) | Long subject cut off | fully visible |
| K4 | Protokoll | Abbreviation „S(“ for „Server (Befehlszeile)“ | letters only |

### Visible reworks, accepted by Lino and implemented on the phone (under 640 px) (23./24.12.)
| No. | Page | Finding | Rework |
|---|---|---|---|
| U1 | Formulare, Tags | „Anderem Newsletter zuweisen“ is on every row, on the phone 3–4 buttons per entry; on „Formulare“ there are four rows of buttons per card | move into „Bearbeiten“ |
| U2 | Personen & Rechte › Rollen (phone) | all checkboxes of all roles open, very long page | roles collapsed, expand per role |

U3 („Tags-Tabelle über die volle Breite“, tags table over the full width) is withdrawn: on the desktop (1440 px) the table is 880 of about 1095 px
wide, not half as wide; 880 px is the intended, tested maximum width.

### Only noted: editor (cards 7A0B5C05, BDCDE5EA)
- Toolbar (undo, redo, phone/desktop, views) 32 px high, spread over three lines on the phone.
- The same bar in „Mails an Leser“ (detail page): 44 px high due to the 44 px rule, but undo, redo, phone and
  desktop only 32 px wide. Not changed (editor).
- „Neuer Entwurf“ (phone, tablet): the tag list is before the editor and pushes it far down with many tags.

### Only noted: menu (card BB05585F, as of 23.12.)
- Structured into „Adressen“, „E-Mails“ and „Verwaltung“. Entries 40 px high; on the phone not all are visible
  without scrolling.

### Minor things without change
- Text links (address of the signup page, „Passwort vergessen?“) are small as finger targets.
- One recipient, one send, one person, one image under „Medien“: on a load error the page heading is missing.

### Side finding: jumps while loading (not fixed, also without these changes)
Phone 390 px with much test data: on „Empfänger“ the first card shifts by 32 px when the data arrives, in the
mail preview it is 20 px (limit of the jump check: 6 px).

## Re-check in the new look (card 68614D67, 24.12.)
M1–M6, K1, K2, K4, U1 and U2 still hold unchanged (browser test “HIG findings” in `e2e/layout.mjs`). K3 had returned for
the envelopes under “Entwürfe” and “Versände” (subject cut off after two lines): fixed, the envelope grows with it. The
points only noted above (editor, menu, text links, jumps while loading) are not part of this card.

Followed up from the acceptance: empty checkboxes were barely visible (1.43 : 1 light, 2.42 : 1 dark), the border now
follows the template (80 % grey, 1.5 px, at least 3 : 1). The disabled radio button in “Formular bearbeiten” had shrunk
to 2 px and now keeps its 13 px.

## Not checked
Dialogs and wizards (set up form, create person, invitation); the 44 px rule does not apply to them either.
Reader pages, real devices.

Re-checked on 23.12. without new findings: detail page of „Medien“, „Mails an Leser“ (list and detail) and Vorlagen with
content on all three sizes, light and dark, full and with a load error; Vorlagen and Medien also empty.

## Strenge Prüfung aller Laborglas-Seiten (Karte 84A94CEE, 24.12.2026)

Zweite Session, nicht die bauende. Stand: 1.0.0-Zweig; lokale Testdaten (`example.test`, Mailpit) in der CI.
Je Seite Handy (390 × 844), Tablet (820 × 1180) und Rechner (1440 × 900), hell und dunkel, voll; dazu leer (vor den
Testdaten), ladend und Ladefehler. Die Prüfbilder erzeugt `make release-images` (in der CI, auf dem
Stand des Pull Requests): jede Seite,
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

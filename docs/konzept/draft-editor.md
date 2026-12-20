# Konzept: Entwurf als ein Werkzeug – Baukasten, Text ändern, Vollbild

Karte 124CE641 (HITL 20.12., Punkt 6). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Alle Bilder
sind Skizzen mit erfundenen Beispieldaten im Aussehen der echten Verwaltung.

Dein Wortlaut: „Entwurf einzeln deutlich besser, mehr Funktionen, Viewport ausnutzen, HTML-Mail-Baukasten (möglichst auch
für Mails, die nicht damit erstellt wurden), Editor zum schnellen Textändern direkt in der Mail ohne HTML, Vollbild für
Vorschau, Baukasten und Editor – wäre geil, wenn das ein Tool wird.“

## Kurz

- **Eine Seite, ein Werkzeug, drei Arten zu arbeiten:** *Gestalten* (Baukasten mit Bausteinen), *Text ändern* (direkt in
  der Mail tippen, für jede Mail, auch fremdes HTML) und *HTML* (für Fachleute). Die Mail steht immer groß in der Mitte,
  so wie sie ankommt.
- **Bildschirm voll nutzen:** Spalten füllen die Fensterhöhe, jede Spalte scrollt für sich (kein Hin- und Herscrollen
  mehr, deckt sich mit Karte CF59EC27). **Vollbild** per Knopf, Esc beendet es.
- **Automatisch speichern** mit „Gespeichert um 10:42“, Rückgängig und Wiederholen.
- **Fremde HTML-Mails** (z. B. aus Mailchimp kopiert) lassen sich sofort im Text ändern; auf Wunsch in Bausteine
  umwandeln, mit Vorher/Nachher.
- **Assistent (MCP) kann dasselbe:** Bausteine lesen und schreiben, eine Textstelle ändern.

## Fragen an dich (je eine Empfehlung)

1. **Drei Arten (Gestalten, Text ändern, HTML) in einem Werkzeug, mit Vollbild** – so? Empfehlung: ja (Bilder 6.1–6.4).
2. **Automatisch speichern** statt Knopf „Speichern“? Empfehlung: ja. Jede Änderung braucht wie heute eine neue
   Test-Mail vor der Freigabe; daran ändert sich nichts.
3. **Textfassung automatisch** aus der Mail erzeugen, mit „selbst schreiben“ als Schalter? Empfehlung: ja. Heute muss
   man Text und HTML getrennt pflegen; das läuft auseinander.
4. **Fremde HTML-Mails:** Text ändern immer, Umwandeln in Bausteine nur auf Knopfdruck mit Vorher/Nachher? Empfehlung: ja
   (Bild 6.5). Automatisch umwandeln würde Mails still verändern.
5. **Baureihenfolge** A → E wie unten? Empfehlung: ja, A und B zuerst (sofort spürbar, für alle Mails).

## Was es heute gibt

| Thema | Heute | Fehlt |
|---|---|---|
| Inhalt | Betreff, reiner Text (Pflicht), HTML (freiwillig, eingeklappt, Code-Feld) | Gestalten ohne HTML-Kenntnisse |
| Vorschau | rechts ab 1280 px, Handy/Rechner, echte Mail im geschützten Rahmen | Ändern in der Vorschau, Vollbild |
| Platz | Formular und Vorschau scrollen mit der Seite; oben oder unten ist immer etwas verdeckt | Spalten in Fensterhöhe |
| Speichern | Knopf „Speichern“ | automatisch, Rückgängig |
| Bilder | `foto_uebernehmen` (Assistent) legt Fotos in die eigene Ablage | Bild hochladen in der Verwaltung |
| Prüfen | Spam-Einschätzung, Test-Mail, Code, Freigabe (bleibt alles) | – |
| Assistent | `entwurf_speichern` mit Text und HTML, `check_draft` | Bausteine, gezielte Textänderung |

## Aufbau der Seite (Bild 6.1)

![Bild 6.1](../../target/concept-images/6-1-gestalten-desktop-hell.png)

*Bild 6.1 · Entwurf, Rechner 1280 × 800, Art „Gestalten“. Hier prüfen: Ist klar, wo man Bausteine holt, wo man sie
einstellt und wo Test und Freigabe stehen?*

- **Kopf:** Betreff als Titel, darunter Speicherstand und Empfänger („Geht an 1.234 Personen … Liste ansehen“, Konzept 7).
  Rechts die drei Schritte Test-Mail → Code → Freigabe mit dem jeweils nächsten Knopf. Der heutige Kasten „Test und
  Freigabe“ wird so zur Leiste und ist immer sichtbar.
- **Werkzeugleiste:** Gestalten | Text ändern | HTML, Rückgängig/Wiederholen, Handy/Rechner, Vollbild.
- **Links (nur Gestalten):** Bausteine zum Hineinziehen oder Antippen; darunter die Einstellungen des gewählten
  Bausteins (Text, Link, Bild, Ausrichtung). Farben kommen aus der Akzentfarbe des Kunden.
- **Mitte:** die Mail in echter Breite. Gewählter Baustein mit Leiste ↑ ↓ Kopieren Löschen; zwischen zwei Bausteinen
  „+ Baustein“. Die Fußzeile mit Abmeldelink ist fest und kommt immer automatisch dazu.
- **Rechts „Prüfen“:** Spam-Einschätzung (vorhanden), Absender (Mailserver-Wahl wie heute), Betreff, Textfassung.

**Bausteine zum Start:** Überschrift, Text (fett, kursiv, Link, Liste), Bild (hochladen oder aus der Foto-Ablage, mit
Beschreibung für Bildschirmleser), Knopf, Zwei Spalten (Bild und Text), Hinweis-Kasten, Trennlinie, Abstand. Mehr nur bei
Bedarf. Der Server baut daraus das Mail-HTML (Tabellen, Stile im Element), damit es in Outlook, Gmail und Apple Mail gleich
aussieht.

## Text direkt in der Mail ändern – auch fremdes HTML (Bild 6.2)

![Bild 6.2](../../target/concept-images/6-2-text-aendern-desktop-dunkel.png)

*Bild 6.2 · Art „Text ändern“ an einer eingefügten Mail, dunkel. Hier prüfen: Reicht der Hinweis oben, damit klar ist,
dass nur Texte und Links geändert werden?*

- Ein Klick in einen Text setzt den Cursor dorthin; man tippt einfach. Kleine Leiste: fett, kursiv, Link.
- **Nur Texte und Links ändern sich**, Aufbau und Gestaltung bleiben Zeichen für Zeichen gleich. Darum geht das mit jeder
  Mail, auch mit HTML aus Mailchimp oder einem anderen Programm.
- Rechts steht, was geändert wurde („3 Texte, 1 Link“), jede Änderung lässt sich zurücknehmen.
- Sicherheit: Die Mail läuft weiter in einem Rahmen ohne Skripte; die Verwaltung setzt nur die Schreibmarke in die
  Textstellen. Kein Code aus einer fremden Mail läuft in der Verwaltung.

## Vollbild (Bild 6.3) und HTML (Bild 6.4)

![Bild 6.3](../../target/concept-images/6-3-vollbild-desktop-hell.png)

*Bild 6.3 · Vollbild mit Handy-Vorschau. Hier prüfen: Leiste und „Vollbild beenden“ genügen?*

Vollbild blendet Seitenleiste und Kopf aus und gilt für alle vier Arten (Gestalten, Text ändern, HTML, Vorschau). Esc oder
„Vollbild beenden“ führt zurück an dieselbe Stelle. Auf dem Handy ist die Seite ohnehin bildschirmfüllend; dort wechselt
eine Leiste oben zwischen Gestalten, Text, HTML und Vorschau (Bilder 6.1 und 6.2 jeweils „Handy“ im Anhang).

![Bild 6.4](../../target/concept-images/6-4-html-desktop-hell.png)

*Bild 6.4 · HTML für Fachleute, links Code, rechts sofort die Mail.*

Wer eine Baukasten-Mail im HTML ändert, macht daraus eingefügtes HTML; vorher fragt die Seite nach. Zurück geht es über
Rückgängig oder eine frühere Fassung.

## Fremde Mail in Bausteine umwandeln (Bild 6.5)

![Bild 6.5](../../target/concept-images/6-5-umwandeln-desktop-hell.png)

*Bild 6.5 · Umwandeln mit Vorher/Nachher. Hier prüfen: Ist klar, dass nichts ohne Vorschau gespeichert wird?*

Der Server erkennt übliche Bereiche (Überschrift, Text, Bild, Knopf). Was er nicht sicher erkennt, bleibt ein
„HTML-Stück“ (Baustein mit festem Inhalt, Text darin weiter direkt änderbar). Nichts geht verloren.

## Verworfene Variante B: Baukasten als eigene Vollbild-Ansicht

![Bild 6.0](../../target/concept-images/6-0-variante-b-desktop-hell.png)

*Bild 6.0 · Variante B: Die Entwurfsseite bleibt schlank, „Mail gestalten“ öffnet den Baukasten als eigene Ansicht.*

Nicht empfohlen: Man wechselt zwischen zwei Ansichten für dieselbe Mail, Test und Freigabe stehen nicht neben dem Gestalten,
und es wären zwei Wege zum Ändern. Variante A (Bilder 6.1–6.4) hat alles auf einer Seite; Vollbild ist nur ein Knopf.

## Zustände

| Zustand | Verhalten |
|---|---|
| Neuer Entwurf (leer) | Mitte zeigt „Ziehen Sie einen Baustein hierher oder fügen Sie HTML ein“ mit Knöpfen „Überschrift und Text“ und „HTML einfügen“ |
| Laden | Platzhalter in Form von Kopf, Leiste und Mail (wie heute `Laden form="formular"`) |
| Nicht gespeichert | roter Hinweis mit Grund, Änderung bleibt, erneuter Versuch alle 10 s; Test-Mail und Freigabe gesperrt, bis gespeichert ist (Bild 6.6) |
| Gleichzeitig geändert | jemand anderes hat gespeichert: Hinweis mit Name und Zeit, „Neu laden“ oder „Meine Fassung behalten“ (alte Fassung bleibt unter „Frühere Fassung“) |
| Bild zu groß oder falsches Format | Meldung am Baustein wie heute bei `foto_uebernehmen` (z. B. HEIC: „bitte als JPEG speichern“) |
| Ohne Recht „Versand bearbeiten“ | nur Vorschau mit Handy/Rechner und Vollbild, Hinweis wer ändern darf (Bild 6.7) |
| Handy | eine Spalte, Leiste Gestalten · Text · HTML · Vorschau; Bausteine als Liste zum Verschieben (Bild 6.1 „Handy“ im Anhang) |

![Bild 6.6](../../target/concept-images/6-6-nicht-gespeichert-desktop-hell.png)

*Bild 6.6 · Änderung nicht gespeichert. Hier prüfen: Ist klar, dass nichts verloren ist und warum Test-Mail gerade nicht geht?*

## Assistent und MCP

| Werkzeug | Neu oder erweitert | Was |
|---|---|---|
| `entwurf_speichern` | erweitert | nimmt wahlweise `blocks` (Liste von Bausteinen) statt `html`; der Server baut dasselbe HTML wie in der Verwaltung |
| `draft_read` | neu | Betreff, Bausteine oder HTML, Textfassung, Empfänger, Stand von Test und Spam-Einschätzung |
| `draft_text_replace` | neu | ändert eine Textstelle („alt“ → „neu“) wie „Text ändern“, auch in fremdem HTML; mehrdeutige Stellen werden abgelehnt |
| `draft_convert_blocks` | neu | Umwandeln mit Probelauf (zeigt erkannte Bausteine, speichert erst mit `ausfuehren`) |

Rechte wie heute: Lesen `versand.lesen`, alles Ändernde `versand.bearbeiten`. Test-Mail, Code und Freigabe bleiben
unverändert, auch die Regel „Freigabe nur mit dem Code aus der letzten Test-Mail“.

## Technik in einem Satz je Punkt

- **Speicher:** `campaigns.blocks` (JSON, leer bei eingefügtem HTML), Migration nur hinzufügend; `html` bleibt das, was
  verschickt wird. Ältere Programmstände lesen weiter `html` und `text`.
- **Eine Stelle für das HTML:** Rust-Modul `mail_blocks` baut aus Bausteinen das HTML; Verwaltung und Assistent nutzen nur
  diese Funktion. Textfassung entsteht im selben Modul.
- **Fassungen:** Jede automatische Speicherung legt höchstens alle 2 Minuten eine Fassung ab (die letzten 30), damit
  „Frühere Fassung“ und Umwandeln umkehrbar sind.
- **Bild hochladen:** nutzt die vorhandene Foto-Ablage (`fotos`, Verkleinern auf 1200 px, JPEG), nur der Weg aus der
  Verwaltung kommt dazu.
- **Tests:** E2E je Art (Gestalten, Text ändern an fremdem HTML, Vollbild, Umwandeln) im Browser und gegen Mailpit:
  die verschickte Mail enthält den geänderten Text, alles andere ist unverändert.

## Baureihenfolge

| Stufe | Inhalt | Nutzen |
|---|---|---|
| A | neuer Aufbau mit Spalten in Fensterhöhe, Leiste Test → Code → Freigabe, Vollbild, automatisch speichern (mit CF59EC27) | sofort mehr Platz, nichts mehr verdeckt |
| B | Text ändern direkt in der Mail, für jedes HTML; MCP `draft_text_replace`, `draft_read` | schnelle Korrekturen ohne HTML |
| C | Baukasten mit acht Bausteinen, Bild hochladen, Textfassung automatisch; MCP `blocks` | neue Mails ohne HTML gestalten |
| D | fremde Mails umwandeln mit Vorher/Nachher; MCP `draft_convert_blocks` | alte Mails weiter im Baukasten pflegen |
| E | später: Entwurf als Vorlage speichern; dasselbe Werkzeug für Formulare (Karte BEFB64DC) | wiederverwenden |

## Nicht dabei

- Kein fremder Editor-Dienst, keine Bilder bei Dritten, kein Öffnungs- oder Klick-Zählen.
- Keine zweite Seite für den Baukasten: alles ist die bisherige Entwurfsseite.

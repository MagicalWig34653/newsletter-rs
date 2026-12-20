# Nachtrag zu Konzept 6: Ein Mail-Werkzeug auch für Systemmails und Bestätigungsseiten

Karte 7B5355B7 (HITL 20.12. 21:39). Stand 21.12.2026. Nachtrag zu `draft-editor.md` (Konzept 6) und `signup-mails.md`
(Anmelde-Mails). **Gebaut wird schon, was beide Konzepte abdecken; dieser Nachtrag klärt nur die zwei Stellen, die dort
fehlen.** Bilder sind echte Ansichten des Werkzeugs mit erfundenen Beispieldaten.

Dein Wortlaut: „Der Mail Builder und HTML Editor und so können auch gebaut werden (für Bestätigungsseiten, System Mails und
Entwürfe etc).“

## Kurz

- **Ein Werkzeug, überall dasselbe:** Entwurf, Anmelde-Mails, Systemmails und Bestätigungsseiten öffnen denselben Editor
  mit der Leiste *Gestalten · Text ändern · HTML · Vorschau*, Rückgängig und Handy/Rechner (Bild N.1). Es gibt keinen
  zweiten Editor und keine zweite Eingabe für Texte.
- **Systemmails an Leser** (heute fester Text im Programm): „Neuer Abmelde-Link“ (die einzige weitere Mail an Leser neben Anmelde- und Willkommens-Mail). Sie steht
  auf derselben Seite wie die Anmelde-Mails, die damit **„Mails an Leser“** heißt, mit denselben Schritten
  Test-Mail → Übernehmen und „Zurück auf Standard“.
- **Bestätigungsseiten** (was Leser im Browser sehen): „Bitte bestätigen“, „Anmeldung bestätigt“, „Abgemeldet“, „Link
  abgelaufen“. Sie stehen auf derselben Seite unter **„Seiten“**, mit *Gestalten* und *Text ändern*, **ohne HTML**
  (Bild N.2). Statt Test-Mail heißt der Schritt **Vorschau → Übernehmen**.
- **Mails der Verwaltung** (Einladung, Anmelde-Link, Zugang, Hinweise zu Sperre und Adresswechsel) bleiben fest: Sie gehen an Personen, die die Verwaltung
  bedienen, nicht an Leser, und tragen Sicherheitslinks.

## Fragen an dich (je eine Empfehlung)

1. **Seiten ohne HTML?** Empfehlung: ja. Eine Seite läuft auf der Adresse des Newsletters; freies HTML könnte dort
   Skripte ausführen oder Formulare nachbauen. Bausteine und „Text ändern“ reichen für Text, Bild, Knopf und Hinweis.
2. **Ein Menüpunkt „Mails an Leser“** statt „Anmelde-Mails“, mit den Abschnitten *Anmeldung*, *Systemmails* und
   *Seiten*? Empfehlung: ja. So findet man jede Mail und jede Seite an einer Stelle.
3. **Mails der Verwaltung fest lassen?** Empfehlung: ja (siehe oben). Ändern ließe sich nur der Begrüßungssatz; das lohnt
   den zweiten Rechte-Weg nicht.

## Was gilt

| Stelle | Arten | Pflichtteile (fest) | Schritte | Ebene |
|---|---|---|---|---|
| Entwurf | Gestalten, Text ändern, HTML | Fußzeile mit Abmeldelink | Test-Mail → Code → Freigabe | je Entwurf |
| Bestätigungs-, Willkommens-Mail | Gestalten, Text ändern, HTML | Bestätigen-Knopf, Fuß mit Impressum | Test-Mail → Übernehmen | je Newsletter |
| Neuer Abmelde-Link | Gestalten, Text ändern, HTML | der jeweilige Link, Fuß | Test-Mail → Übernehmen | je Newsletter |
| Bestätigungsseiten | Gestalten, Text ändern | Rahmen mit Name und Akzentfarbe, Links zu Impressum und Datenschutz | Vorschau → Übernehmen | je Newsletter |

Platzhalter wie in den Anmelde-Mails (`{{newsletter}}`, `{{customer}}`; dazu `{{unsubscribe_link}}` als Pflicht in der Mail „Neuer Abmelde-Link“). Ein fehlender Pflicht-Link sperrt Test-Mail und Übernehmen
wie in Bild A.4 der Anmelde-Mails.

## Bilder

*Bild N.1 · Derselbe Editor im Entwurf, Art „Gestalten“, Rechner hell. Hier prüfen: Ist das der Editor, den du für
Systemmails und Seiten erwartest?*

*Bild N.2 · Eine Bestätigungsseite im selben Editor: ohne „HTML“, Fuß der Seite fest. Hier prüfen: Reicht das für die
Seiten nach Anmeldung und Abmeldung?*

## Technik in einem Satz je Punkt

- **Eine Tabelle:** Systemmails und Seiten kommen als weitere Arten in die Tabelle der Anmelde-Mails (`signup_mails`,
  Spalte `kind`), mit Entwurf und übernommener Fassung wie dort; keine zweite Tabelle.
- **Ein Baumodul:** Mails und Seiten entstehen aus `mail_blocks` (Bausteine → HTML und Text); Seiten bekommen den Rahmen
  der Leser-Seiten statt des Mail-Rahmens.
- **Ein Editor:** `MailEditor.svelte`; die Seite gibt nur an, welche Arten erlaubt sind (Seiten: ohne „HTML“).
- **MCP:** die Werkzeuge der Anmelde-Mails nehmen die neuen Arten mit; kein neues Werkzeug.

## Nicht dabei

- Keine eigenen Seiten außerhalb des Anmelde- und Abmelde-Wegs (das wäre der Formular-Gestalter, Karte BEFB64DC).
- Keine Änderung an Mails der Verwaltung.

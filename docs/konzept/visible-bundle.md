# Konzept: Branding, Einstellungen, Anmeldeseite, Link-Vorschau, Tab-Symbol, Schutz vor Bots

Stand 22.12.2026. **Vorschlag, noch nichts gebaut.** Karten: 792E646C, E2A85267, 6E3E358F, F687B460, 93BCF6BA
(mit 4E74AE45). Bilder: `docs/bilder/visible-bundle-concept/` (Rechner und Handy, hell und dunkel, erfundene Daten;
Skript `visible-bundle-mockups.mjs`). Ein Ja gilt für alles; danach wird ohne weiteres Konzept gebaut.

## 1. Einstellungen gegliedert (792E646C)

Links die Kategorien, rechts nur die gewählte; am Handy eine Liste mit Unterseiten. Suche über alle Einstellungen,
Speichern je Kategorie mit Hinweis auf Ungespeichertes. Jede Einstellung genau einmal, Rechte und alte Sprungmarken
(`#logo`, `#contact`, …) bleiben gültig und öffnen die passende Kategorie.

| Kategorie | Inhalt (heute auf einer langen Seite) |
|---|---|
| Branding | Logo, Akzentfarbe; neu: Logo für dunkel, Symbol, Schrift, Link-Vorschau |
| Anmeldung | Anmeldeseite an/aus, Adresse, „Seite bearbeiten“, Thema, Website-Schlüssel |
| Versand | Zustellversuche, Bericht-Adressen, Test-Adressen, Verweis auf Mailserver |
| Kontakt und Rechtliches | Kontaktdaten, Impressum, Datenschutz, Stand der Einwilligung |
| Zuweisen | Newsletter, Adresse in E-Mails, Website-Anbindung einem anderen geben |
| Aussehen der Verwaltung | neu, gilt für alle; nur mit dem Recht für Servereinstellungen |

- „Schutz“ ist keine Kategorie: Er bekommt die eigene Seite (Abschnitt 5).
- Mailserver, Newsletter und Server bleiben in der Seitenleiste (eigene Listen, eigene Rechte). Das Gruppieren des
  Menüs ist Karte 9F055689 und hier nicht enthalten.
- „Adresse in E-Mails“ (eigene Domain) steht bis zum Umzug aus 5F17216F unter „Anmeldung“.

![Einstellungen gegliedert](../bilder/visible-bundle-concept/1-settings-light.webp)

## 2. Branding (792E646C)

- Je Newsletter: Logo hell und dunkel, quadratisches Symbol, Akzentfarbe, Schrift (drei Schriften, die jedes
  Mailprogramm kennt: ohne Serifen, mit Serifen, Verdana), Link-Vorschau. Wirkt auf Anmeldeseite, Bestätigungs- und
  Abmeldeseiten, Systemmails, Formulare und als Startwert im Mail-Editor.
- Der Name wird nur angezeigt; geändert wird er wie heute unter „Newsletter“ (Entscheidung 21.12., AB3A585F).
- Kontaktdaten stehen nur unter „Kontakt und Rechtliches“.
- Live-Vorschau für Anmeldeseite, Mail und Browser-Tab (die der Verwaltung steht bei deren Aussehen); Warnung bei schwachem Kontrast; „Auf Standard zurücksetzen“.
- Ohne neue Angaben sieht alles aus wie heute (Kubus bleibt unverändert).
- Verwaltung: Name, Logo, Symbol, Farbe für Verwaltung, deren Anmeldeseite und das App-Symbol.

![Branding je Newsletter](../bilder/visible-bundle-concept/2-branding-light.webp)

![Aussehen der Verwaltung](../bilder/visible-bundle-concept/6-admin-look-light.webp)

## 3. Anmeldeseite als Systemseite (E2A85267)

- Neue Seite „Anmeldeseite“ unter „Mails an Leser“ → Seiten, gleicher Baustein-Editor, Vorschau und Veröffentlichen.
- „Anmeldeformular“ ist ein fester Baustein: verschiebbar, nicht löschbar, nicht doppelt. Feld, Auswahl mehrerer
  Newsletter, Prüfung und Einwilligung gehören dazu; einstellbar ist der Text auf dem Knopf. Impressum und Datenschutz
  bleiben immer im Fuß.
- Überschrift und Einleitung werden beim Umbau zu Bausteinen; die Felder dafür verschwinden aus den Einstellungen.
  Bis zur ersten Änderung sieht die Seite aus wie heute.

![Anmeldeseite im Editor](../bilder/visible-bundle-concept/3-signup-page-light.webp)

## 4. Tab-Symbol und Link-Vorschau (F687B460, 6E3E358F)

- Alle Leserseiten zeigen das Symbol des Newsletters, auch auf der eigenen Domain des Kunden. Ohne eigenes Symbol:
  Anfangsbuchstabe auf Akzentfarbe. Nie das Zeichen der Newsletter-App.
- Die Anmeldeseite bekommt Titel, Beschreibung und Bild für geteilte Links. Ohne Angaben: Überschrift, Einleitung,
  Logo auf Akzentfarbe.
- Bestätigungs-, Abmelde- und Austragen-Seiten bekommen keine Vorschau und `noindex`: Ihr Link ist persönlich.

![Tab-Symbol und Link-Vorschau](../bilder/visible-bundle-concept/4-tab-and-link-light.webp)

## 5. Seite „Schutz vor Bots“ (93BCF6BA, 4E74AE45)

- Eigener Menüpunkt; die Karte „Schutz“ verschwindet aus den Einstellungen (Recht wie heute).
- Je Weg eine Auswahl: Anmeldeseite „Keine / Torwache“, je Formular „Keine / Torwache / Turnstile“, nie beides; der
  Server prüft das. Der heutige Stand wird genau übernommen. Turnstile-Schlüssel bleiben im Formular (0093463C);
  die Auswahl ist auf dieser Seite und im Formular-Dialog nur ein Verweis hierher.
- Schalter „Statuszeile unter dem Knopf“, Standard aus (nur bei Fehlern, wie seit 21.12.).
- Verlauf 30 Tage wie heute, dazu Gründe der Abweisungen als Zahlen, ohne IP-Adressen.
- Schwierigkeit und IP-Sperrliste (aus der Karte) sind **nicht** in diesem Paket; erst bei Bedarf.

![Schutz vor Bots](../bilder/visible-bundle-concept/5-bot-protection-light.webp)

![Sonderfälle](../bilder/visible-bundle-concept/7-states-light.webp)

## Gleiches über MCP

- `newsletter_settings` / `newsletter_settings_save`: alle bisherigen Felder bleiben gültig. `ueberschrift`,
  `einleitung`, `knopf` ändern die passenden Bausteine der Anmeldeseite. Neu: Logo dunkel, Symbol, Schrift,
  Vorschau-Titel, -Text, -Bild.
- Anmeldeseite über die vorhandenen Werkzeuge der Mails an Leser (neue Seitenart `page_signup`).
- `signup_protection` / `signup_protection_save`: dazu Statuszeile und Auswahl je Formular.
- Aussehen der Verwaltung: neues Werkzeug, nur mit dem Recht für Servereinstellungen.

## Reihenfolge des Baus

1. Offene Arbeiten zuerst landen: PR 240 (Absender und Domains) und PR 267 (055890AC), sonst bauen wir zweimal.
2. Seite „Schutz vor Bots“ mit Statuszeilen-Schalter (Speichern und MCP dafür entstehen schon in
   `brain/nl-torwache-status-setting`, unsichtbar; die Seite setzt darauf auf).
3. Einstellungen gliedern, ohne neue Funktion, mit den Seitenköpfen der anderen Seiten.
4. Branding je Newsletter, danach Aussehen der Verwaltung.
5. Tab-Symbol und Link-Vorschau.
6. Anmeldeseite im Editor.

2 und 6 können parallel zu 3 bis 5 laufen; 5 braucht das Symbol aus 4.

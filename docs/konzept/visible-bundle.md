# Konzept: Branding, Einstellungen, Anmeldeseite, Link-Vorschau, Tab-Symbol, Schutz vor Bots

Stand 22.12.2026. **Vorschlag, noch nichts gebaut.** Karten: 792E646C, E2A85267, 6E3E358F, F687B460, 93BCF6BA
(mit 4E74AE45). Bilder: `docs/bilder/visible-bundle-concept/` (Rechner und Handy, hell und dunkel, erfundene Daten;
Skript `visible-bundle-mockups.mjs`), alle Tafeln am Ende dieses Dokuments. Ein Ja gilt für alles; danach wird ohne weiteres Konzept gebaut.

## 1. Einstellungen gegliedert (792E646C)

Links die Kategorien, rechts nur die gewählte; am Handy eine Liste mit Unterseiten. Suche über alle Einstellungen,
Speichern je Kategorie mit Hinweis auf Ungespeichertes. Jede Einstellung genau einmal, Rechte und alte Sprungmarken
(`#logo`, `#contact`, …) bleiben gültig und öffnen die passende Kategorie.

| Heute auf der Seite „Einstellungen“ | Neuer Platz |
|---|---|
| Newsletter-Name (nur Anzeige) | Branding (nur Anzeige) |
| Akzentfarbe, Logo | Branding |
| Anmeldeseite an/aus und Adresse | Anmeldung |
| **Bestätigungs-Mail an/aus**, Warnung, Link zum Mailtext | Anmeldung (bleibt wie heute; die Warnung verweist auf „Schutz vor Bots“) |
| Überschrift, Einleitung, Knopf | Editor der Anmeldeseite (Abschnitt 3) |
| Thema | Anmeldung |
| Adresse in E-Mails samt Weg, Schlüsseldatei, früheren Adressen | Anmeldung, bis 5F17216F sie verschiebt |
| Website-Anbindung (Stand, entfernen) | Anmeldung |
| Absender (Anzeige), Verweis auf Mailserver | Versand |
| Zustellversuche, Bericht-Adressen, Test-Adressen | Versand |
| Kontaktdaten, Impressum, Datenschutz, Stand der Einwilligung | Kontakt und Rechtliches |
| Zuweisen: Newsletter, Adresse in E-Mails, Website-Anbindung | Zuweisen |
| Schutz vor automatischen Anmeldungen | eigene Seite (Abschnitt 5) |
| (neu) Name, Logo, Symbol, Farbe der Verwaltung | Aussehen der Verwaltung, „für alle Newsletter“ |

- Wer nur lesen darf, sieht dieselben Kategorien mit den Werten, ohne Eingaben.
- Mailserver, Newsletter und Server bleiben in der Seitenleiste (eigene Listen, eigene Rechte). Das Gruppieren des
  Menüs ist Karte 9F055689 und hier nicht enthalten.

## 2. Branding (792E646C)

- Je Newsletter: Logo hell und dunkel, quadratisches Symbol (je wählen, ändern, entfernen), Akzentfarbe, Schrift
  (ohne Serifen, mit Serifen, Verdana: kennt jedes Mailprogramm), Link-Vorschau. Wirkt auf Anmeldeseite,
  Bestätigungs- und Abmeldeseiten, Systemmails, Formulare und als Startwert im Mail-Editor.
- Der Name wird nur angezeigt; geändert wird er wie heute unter „Newsletter“ (Entscheidung 21.12., AB3A585F).
- Kontaktdaten stehen nur unter „Kontakt und Rechtliches“.
- Live-Vorschau für Anmeldeseite, Mail und Browser-Tab; „Auf Standard zurücksetzen“.
- Lesbarkeit: Warnung, wenn weiße Schrift auf der Farbe schwer lesbar ist. Farbige Schrift (Name, Verweise) wird auf
  dunklem Grund automatisch aufgehellt, auf hellem abgedunkelt, bis sie lesbar ist (Kontrast mindestens 4,5 : 1).
- Ohne neue Angaben sieht alles aus wie heute (Kubus bleibt unverändert).
- Aussehen der Verwaltung: Name, Logo, Symbol, Farbe für Verwaltung, deren Anmeldeseite und das App-Symbol. Gilt für
  alle Newsletter, nur mit dem Recht für Servereinstellungen.

## 3. Anmeldeseite als Systemseite (E2A85267)

- Neue Seite „Anmeldeseite“ unter „Mails an Leser“ → Seiten, gleicher Baustein-Editor, Vorschau und Veröffentlichen.
- „Anmeldeformular“ ist ein fester Baustein: verschiebbar, nicht löschbar, nicht doppelt. Feld, Haken, Auswahl
  mehrerer Newsletter und Prüfung gehören dazu; einstellbar ist der Text auf dem Knopf. Impressum und Datenschutz
  bleiben immer im Fuß.
- Der Einwilligungssatz am Haken bleibt wie heute fester Text des Programms, nicht änderbar. Er ist der Nachweis:
  Ändert ihn eine neue Programmversion, zählt der Stand hoch, und jede Anmeldung speichert den Stand, dem zugestimmt
  wurde. Bei mehreren Newslettern sind die Auswahl-Haken selbst die Einwilligung.
- Überschrift und Einleitung werden beim Umbau zu Bausteinen; die Felder dafür verschwinden aus den Einstellungen.
  Bis zur ersten Änderung sieht die Seite aus wie heute.
- „Auf Standardseite zurücksetzen“ verwirft den eigenen Aufbau, nach Rückfrage.

## 4. Tab-Symbol und Link-Vorschau (F687B460, 6E3E358F)

- Alle Leserseiten zeigen das Symbol des Newsletters, auch auf der eigenen Domain des Kunden. Ohne eigenes Symbol:
  Anfangsbuchstabe auf Akzentfarbe. Nie das Zeichen der Newsletter-App.
- Die Anmeldeseite bekommt Titel, Beschreibung und Bild für geteilte Links. Ohne Angaben: Überschrift, Einleitung,
  Logo auf Akzentfarbe.
- Bestätigungs-, Abmelde- und Austragen-Seiten bekommen keine Vorschau und `noindex`: Ihr Link ist persönlich.

## 5. Seite „Schutz vor Bots“ (93BCF6BA, 4E74AE45)

Eigener Menüpunkt; die Karte „Schutz“ verschwindet aus den Einstellungen. Rechte wie heute, ohne Recht nur Anzeige.

- **Hauptschalter** „Schutz einschalten“ wie heute.
- **Anmeldeseite:** Adresse des Programms und eigene Domain getrennt, je „Keine / Eigene Prüfung“; ohne eigene Domain
  steht dort „noch nicht eingerichtet“.
- **Formulare:** je Formular „Keine / Eigene Prüfung / Turnstile“, nie beides; der Server prüft das. Dazu wie heute
  „Adressen Ihrer Website“: Nur von dort nimmt die eigene Prüfung Formulare an.
- **PHP-Bibliothek:** prüft wie heute auf dem Server der Website mit Turnstile; ihre Anmeldungen zählen bei den
  Formularen.
- **Übernahme:** Ist der Formular-Weg heute an, steht jedes Formular auf „Eigene Prüfung“, sonst auf „Turnstile“ (wenn
  am Formular eingeschaltet) oder „Keine“. Domain, Systemadresse, Adressen und Hauptschalter bleiben. Neuen Code muss
  nur kopieren, wer die Auswahl eines Formulars ändert.
- **Turnstile-Schlüssel** (Site Key, Secret Key) bleiben im Formular (0093463C). Gewählt wird nur auf dieser Seite;
  der Formular-Dialog verweist hierher.
- **Statuszeile:** ein Schalter für den Newsletter (Standard aus: nur bei Fehlern), daneben je Stelle mit eigener
  Prüfung „Wie oben / Zeigen / Nur bei Fehlern“. Eine Angabe im Code der Website (`data-status`) hat Vorrang. Fehler
  bleiben immer sichtbar. Speichern und MCP dafür kommen aus PR 274.
- **Verlauf** 30 Tage je Weg wie heute (Systemadresse, eigene Domain, Formulare) mit Zahlen je Tag; neu dazu die
  Gründe der Abweisungen als Zahlen, ohne IP-Adressen.
- Schwierigkeit und IP-Sperrliste (aus der Karte) sind **nicht** in diesem Paket; erst bei Bedarf.

## Gleiches über MCP

- `newsletter_settings` / `newsletter_settings_save`: alle bisherigen Felder bleiben gültig. `ueberschrift`,
  `einleitung`, `knopf` ändern die passenden Bausteine der Anmeldeseite. Neu: Logo dunkel, Symbol, Schrift,
  Vorschau-Titel, -Text, -Bild.
- Anmeldeseite über die vorhandenen Werkzeuge der Mails an Leser (neue Seitenart `page_signup`).
- `signup_protection` / `signup_protection_save`: dazu Auswahl je Formular und Gründe; Statuszeile aus PR 274. Das alte
  Feld für den Formular-Weg bleibt gültig und setzt alle Formulare auf einmal.
- Aussehen der Verwaltung: neues Werkzeug, nur mit dem Recht für Servereinstellungen.

## Reihenfolge des Baus

1. Offene Arbeiten zuerst landen: PR 240 (Absender und Domains), PR 267 (055890AC) und PR 274 (Statuszeile), sonst bauen wir zweimal.
2. Seite „Schutz vor Bots“ (setzt auf PR 274 auf: Statuszeile, Speichern und MCP).
3. Einstellungen gliedern, ohne neue Funktion, mit den Seitenköpfen der anderen Seiten.
4. Branding je Newsletter, danach Aussehen der Verwaltung.
5. Tab-Symbol und Link-Vorschau.
6. Anmeldeseite im Editor.

2 und 6 können parallel zu 3 bis 5 laufen; 5 braucht das Symbol aus 4.

<div style="break-before:page">
<img src="../bilder/visible-bundle-concept/1-settings-light.webp" alt="Einstellungen gegliedert, hell" style="display:block;margin:0 auto 4mm;max-height:122mm">
<img src="../bilder/visible-bundle-concept/1-settings-dark.webp" alt="Einstellungen gegliedert, dunkel" style="display:block;margin:0 auto 4mm;max-height:122mm">
</div>

<div style="break-before:page">
<img src="../bilder/visible-bundle-concept/2-branding-light.webp" alt="Branding je Newsletter, hell" style="display:block;margin:0 auto 4mm;max-height:122mm">
<img src="../bilder/visible-bundle-concept/2-branding-dark.webp" alt="Branding je Newsletter, dunkel" style="display:block;margin:0 auto 4mm;max-height:122mm">
</div>

<div style="break-before:page">
<img src="../bilder/visible-bundle-concept/3-signup-page-light.webp" alt="Anmeldeseite im Editor, hell" style="display:block;margin:0 auto 4mm;max-height:122mm">
<img src="../bilder/visible-bundle-concept/3-signup-page-dark.webp" alt="Anmeldeseite im Editor, dunkel" style="display:block;margin:0 auto 4mm;max-height:122mm">
</div>

<div style="break-before:page">
<img src="../bilder/visible-bundle-concept/4-tab-and-link-light.webp" alt="Tab-Symbol und Link-Vorschau, hell" style="display:block;margin:0 auto 4mm;max-height:122mm">
<img src="../bilder/visible-bundle-concept/4-tab-and-link-dark.webp" alt="Tab-Symbol und Link-Vorschau, dunkel" style="display:block;margin:0 auto 4mm;max-height:122mm">
</div>

<div style="break-before:page">
<img src="../bilder/visible-bundle-concept/5-bot-protection-light.webp" alt="Schutz vor Bots, hell" style="display:block;margin:0 auto 4mm;max-height:122mm">
<img src="../bilder/visible-bundle-concept/5-bot-protection-dark.webp" alt="Schutz vor Bots, dunkel" style="display:block;margin:0 auto 4mm;max-height:122mm">
</div>

<div style="break-before:page">
<img src="../bilder/visible-bundle-concept/6-admin-look-light.webp" alt="Aussehen der Verwaltung, hell" style="display:block;margin:0 auto 4mm;max-height:122mm">
<img src="../bilder/visible-bundle-concept/6-admin-look-dark.webp" alt="Aussehen der Verwaltung, dunkel" style="display:block;margin:0 auto 4mm;max-height:122mm">
</div>

<div style="break-before:page">
<img src="../bilder/visible-bundle-concept/7-states-light.webp" alt="Leer, Laden, Fehler, nur Lesen, hell" style="display:block;margin:0 auto 4mm;max-height:122mm">
<img src="../bilder/visible-bundle-concept/7-states-dark.webp" alt="Leer, Laden, Fehler, nur Lesen, dunkel" style="display:block;margin:0 auto 4mm;max-height:122mm">
</div>

<div style="break-before:page">
<img src="../bilder/visible-bundle-concept/8-other-categories-light.webp" alt="Versand, Kontakt, Zuweisen, hell" style="display:block;margin:0 auto 4mm;max-height:122mm">
<img src="../bilder/visible-bundle-concept/8-other-categories-dark.webp" alt="Versand, Kontakt, Zuweisen, dunkel" style="display:block;margin:0 auto 4mm;max-height:122mm">
</div>

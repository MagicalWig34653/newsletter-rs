# Konzept: Eigener Menüpunkt für Domains und Website-Anbindung (SDK)

Karte E056A6B6 (HITL 20.12., Punkt 12). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Abgestimmt mit
„Senden im Namen einer anderen Domain“ (Karte D0973A91, eigenes Konzept). Bilder sind Skizzen mit erfundenen
Beispieldaten.

## Kurz

- Neuer Menüpunkt **„Domains & Website“** unter Verwaltung, nach „Mailserver“.
- **Je Domain eine Karte:** wofür sie genutzt wird (Absender, „Senden im Namen“, Adresse in E-Mails, Formular), die nötigen
  **DNS-Einträge als Tabelle** mit Stand „gefunden / fehlt“ und „Jetzt prüfen“. Das System prüft zusätzlich täglich.
- **Website-Anbindung (SDK)** als eigene Karte: Schlüssel, Anleitung und Download, Sicherheitsprüfung, letzter Kontakt.
- Diese Teile **ziehen um** und stehen danach nur noch hier (siehe Tabelle). Im Menü heißt es „Website“, nicht „SDK“.

## Fragen an dich

1. **Neuer Menüpunkt „Domains & Website“** (Bild 12.1)? Empfehlung: ja.
2. **Umziehen statt verlinken:** „Adresse in E-Mails“ und „Anmeldung über die eigene Website“ verlassen „Einstellungen“,
   der Erklärkasten „Absender-Domain vorbereiten“ verlässt „Mailserver“? Empfehlung: ja; an der alten Stelle bleibt nur
   ein Satz mit Link, keine zweite Bedienung.
3. **Wer sieht die Seite?** Empfehlung: wer `kunde.verwalten` oder `mailserver.verwalten` hat; jede Karte nur mit ihrem Recht.

## Was es heute gibt und wohin es geht

| Heute | Wo | Künftig |
|---|---|---|
| Adresse in E-Mails (System, eigene Domain per CNAME, Seite auf Ihrer Website), frühere Adressen | Einstellungen | Domain-Karte (Verwendung „Adresse in E-Mails“) und Website-Karte |
| Anmeldung über die eigene Website: Schlüssel, Turnstile | Einstellungen | Karte „Website-Anbindung“ |
| Adresse je Formular (überschreibt den Standard) | Formulare | bleibt am Formular; die Domain-Karte zeigt „Formular …“ als Verwendung |
| „Absender-Domain vorbereiten“ (SPF, DKIM, DMARC als Erklärung) | Mailserver | Domain-Karte mit echten Einträgen und Prüfung |
| Domain-Prüfung je Mailserver (SPF, DKIM, DMARC, Sperrlisten; Konzept „Zustellbarkeit“, angenommen 19.12.) | geplant „Zustellung“ | Prüfergebnis der DNS-Einträge erscheint auf der Domain-Karte; Sperrlisten und Rückläufer bleiben bei „Zustellung“ |
| Senden im Namen einer anderen Domain (D0973A91) | noch nicht gebaut | Domain-Karte mit Verwendung „Senden im Namen“; Schlüssel und Regeln legt das eigene Konzept fest |
| MCP `customer_link_check`, `optin_way_link_address` | Assistent | bleiben; neu `domains` und `domain_check` |

## So sieht es aus

![Bild 12.1](../../target/concept-images/12-1-domains-desktop-hell.png)

*Bild 12.1 · Domains & Website mit zwei Domains und der Website-Anbindung. Hier prüfen: Ist sofort klar, welcher Eintrag
fehlt und wo man ihn anlegt?*

Auf dem Handy werden die Tabellen zu Karten je Eintrag (Bild 12.1 „Handy“ im Anhang).

## Verworfene Variante und Zustände

Verworfen: alles an der alten Stelle lassen und nur verlinken. Dann gäbe es drei Orte (Einstellungen, Mailserver, Formulare)
mit je einem Teil der DNS-Hinweise, und „Senden im Namen“ bräuchte einen vierten.

| Zustand | Verhalten |
|---|---|
| Noch keine Domain | Satz „Ohne eigene Domain laufen Mails und Links über die Adresse des Systems.“ mit „Domain hinzufügen“ |
| Eintrag fehlt | gelb mit Warnzeichen und Text „fehlt“, Wert zum Kopieren, Hinweis „beim Anbieter Ihrer Domain anlegen“ |
| Prüfung klappt nicht | „nicht geprüft“ mit Grund und letzter erfolgreicher Prüfung, nie „fehlt“ (Bild 12.2) |
| Ohne Recht | Karte fehlt; Seite nur mit mindestens einer Karte im Menü |

![Bild 12.2](../../target/concept-images/12-2-nicht-geprueft-desktop-hell.png)

*Bild 12.2 · Prüfung hat nicht geklappt.*

## Technik

- Tabelle `domains` (Kunde, Name, zuletzt geprüft, Ergebnis je Eintrag); die Verwendungen werden nicht gespeichert,
  sondern aus Mailservern (Absender), Adresse in E-Mails, Formularen und D0973A91 abgeleitet, damit nichts auseinanderläuft.
  Eine Domain entsteht von selbst, sobald sie irgendwo genutzt wird; „Domain hinzufügen“ ist für die Vorbereitung.
- **Eine DNS-Prüfung** für alles (die geplante aus „Zustellbarkeit“, Paket A), mit Gegenprobe; Fehler heißen „nicht
  geprüft“, nie „fehlt“.
- Täglicher Lauf im vorhandenen Versandlauf; Warnung in der Übersicht, wenn ein genutzter Eintrag fehlt.
- MCP: `domains` (lesen mit Einträgen und Stand), `domain_check` (jetzt prüfen). Rechte wie in Frage 3.
- E2E mit eigenem Test-DNS (Container `newsletter-rs-e2e-dns`): Eintrag fehlt → „fehlt“, angelegt → „gefunden“.

## Baureihenfolge

1. Seite mit Website-Karte und „Adresse in E-Mails“ (Umzug, keine neue Funktion).
2. Domain-Karten mit DNS-Prüfung (gemeinsam mit Paket A „Zustellbarkeit“).
3. Verwendung „Senden im Namen“, sobald D0973A91 angenommen ist.

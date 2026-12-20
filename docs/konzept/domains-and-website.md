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
| Adresse in E-Mails (System, eigene Domain per CNAME, Seite auf Ihrer Website), frühere Adressen | Einstellungen | Domain-Karte (Verwendung „Adresse in E-Mails“, darunter „auch für Medien“) und Website-Karte |
| Links zu Medien (Konzept Medien, `media.md`) | noch nicht gebaut (heute Foto-Links) | keine eigene Einstellung: laufen über „Adresse in E-Mails“; die Domain-Karte nennt „Medien“ bei dieser Verwendung |
| Anmeldung über die eigene Website: Schlüssel, Turnstile | Einstellungen | Karte „Website-Anbindung“ |
| Adresse je Formular (überschreibt den Standard) | Formulare | bleibt am Formular; die Domain-Karte zeigt „Formular …“ als Verwendung |
| „Absender-Domain vorbereiten“ (SPF, DKIM, DMARC als Erklärung) | Mailserver | Domain-Karte mit echten Einträgen und Prüfung |
| Domain-Prüfung je Mailserver (SPF, DKIM, DMARC, Sperrlisten; Konzept „Zustellbarkeit“, angenommen 19.12.) | geplant „Zustellung“ | Prüfergebnis der DNS-Einträge erscheint auf der Domain-Karte; Sperrlisten und Rückläufer bleiben bei „Zustellung“ |
| Senden im Namen einer anderen Domain (D0973A91) | noch nicht gebaut | Domain-Karte mit Verwendung „Senden im Namen“; Schlüssel und Regeln legt das eigene Konzept fest |
| MCP `customer_link_check`, `optin_way_link_address` | Assistent | bleiben; neu `domains`, `domain_check`, `domain_add`, `domain_remove`, `link_address_set` |

## So sieht es aus

![Bild 12.1](../../target/concept-images/12-1-domains-desktop-hell.png)

*Bild 12.1 · Domains & Website mit zwei Domains, der Wahl „Adresse in E-Mails“ und der Website-Anbindung. Hier prüfen:
Ist sofort klar, welcher Eintrag fehlt, wo man ihn kopiert und wo man die Adresse in E-Mails wählt?*

| 12.1 Rechner dunkel | 12.1 Handy hell | 12.1 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/12-1-domains-desktop-dunkel.png) | ![](../../target/concept-images/12-1-domains-phone-hell.png) | ![](../../target/concept-images/12-1-domains-phone-dunkel.png) |

- **Kopieren:** Neben Name und Wert jedes DNS-Eintrags steht ein Kopier-Zeichen; ein Klick kopiert genau diesen Text
  (Rückmeldung „Kopiert“).
- **Adresse in E-Mails:** Die Wahl aus den Einstellungen zieht hierher: Systemadresse, eigene Subdomain oder Seite auf der
  eigenen Website. Wählbar ist nur, was eingerichtet und geprüft ist; sonst steht dort, was fehlt.
- **Entfernen:** an jeder Domain. Wird sie noch genutzt (Absender, Adresse in E-Mails, Formular), ist „Entfernen“
  gesperrt und der Satz darunter nennt, was sie nutzt. Sonst fragt die Seite nach und entfernt nur den Eintrag in der
  Verwaltung, nie etwas beim Anbieter der Domain.

Auf dem Handy werden die Tabellen zu Karten je Eintrag (Bild 12.1 Handy, unten neben dem Rechner-Bild).

![Bild 12.3](../../target/concept-images/12-3-hinzufuegen-desktop-hell.png)

*Bild 12.3 · „Domain hinzufügen“: Name und Zweck wählen, danach zeigt die Karte die nötigen Einträge. Hier prüfen: Reichen
die drei Zwecke, und ist klar, dass erst danach DNS-Einträge kommen?*

| 12.3 Rechner dunkel | 12.3 Handy hell | 12.3 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/12-3-hinzufuegen-desktop-dunkel.png) | ![](../../target/concept-images/12-3-hinzufuegen-phone-hell.png) | ![](../../target/concept-images/12-3-hinzufuegen-phone-dunkel.png) |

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

*Bild 12.2 · Prüfung hat nicht geklappt. Hier prüfen: Ist klar, dass „nicht geprüft“ nicht „fehlt“ heißt?*

| 12.2 Rechner dunkel | 12.2 Handy hell | 12.2 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/12-2-nicht-geprueft-desktop-dunkel.png) | ![](../../target/concept-images/12-2-nicht-geprueft-phone-hell.png) | ![](../../target/concept-images/12-2-nicht-geprueft-phone-dunkel.png) |

## Technik

- Tabelle `domains` (Kunde, Name, zuletzt geprüft, Ergebnis je Eintrag); die Verwendungen werden nicht gespeichert,
  sondern aus Mailservern (Absender), Adresse in E-Mails (samt Medien), Formularen und D0973A91 abgeleitet, damit nichts auseinanderläuft.
  Eine Domain entsteht von selbst, sobald sie irgendwo genutzt wird; „Domain hinzufügen“ ist für die Vorbereitung.
- **Eine DNS-Prüfung** für alles (die geplante aus „Zustellbarkeit“, Paket A), mit Gegenprobe; Fehler heißen „nicht
  geprüft“, nie „fehlt“.
- Täglicher Lauf im vorhandenen Versandlauf; Warnung in der Übersicht, wenn ein genutzter Eintrag fehlt.
- MCP: `domains` (lesen mit Einträgen und Stand), `domain_check` (jetzt prüfen), `domain_add` (Name und Zweck, Antwort
  mit den nötigen Einträgen), `domain_remove` (abgelehnt mit Grund, solange genutzt) und `link_address_set` (Systemadresse,
  Subdomain oder Website-Seite; abgelehnt, solange nicht eingerichtet). Rechte wie in Frage 3.
- E2E mit eigenem Test-DNS (Container `newsletter-rs-e2e-dns`): Eintrag fehlt → „fehlt“, angelegt → „gefunden“.

## Baureihenfolge

1. Seite mit Website-Karte und „Adresse in E-Mails“ (Umzug, keine neue Funktion).
2. Domain-Karten mit DNS-Prüfung (gemeinsam mit Paket A „Zustellbarkeit“).
3. Verwendung „Senden im Namen“, sobald D0973A91 angenommen ist.

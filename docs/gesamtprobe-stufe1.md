# Gesamtprobe erste Stufe

Stand 5.12.2026, Stand des Programms: `main` (Abbild `newsletter-rs:gesamtprobe`, aus diesem Zweig gebaut).
Der ganze Ablauf vom ersten Verwalter bis zum Versand lief einmal komplett durch, so wie ihn die
[Deploy-Anleitung](deploy-anleitung.md) für den Server beschreibt, nur lokal: Docker Compose
(`deploy/compose.beispiel.yml`) mit Programm, MariaDB und Mailpit. Alles mit erfundenen Adressen unter
`example.test`; es ging keine Mail hinaus, es liegen keine Kunden- oder Abonnentendaten im Repo.

Wiederholen: `make gesamtprobe` (baut das Abbild, startet den Stack, spielt alles durch, räumt ab). Der Lauf prüft
jeden Schritt mit Zusicherungen und bricht beim ersten Fehler ab (`scripts/gesamtprobe.sh`, `scripts/gesamtprobe.mjs`).
Der wörtliche Mitschnitt samt Antworten des Assistenten steht in [abnahme/gesamtprobe-ablauf.md](abnahme/gesamtprobe-ablauf.md).

## Ergebnis

**Grün, keine Fehler im Ablauf, 0 Zeilen WARN/ERROR im Log des Programms, keine Konsolenfehler im Browser.**
Gesamtdauer des Laufs 158 Sekunden, davon 121 Sekunden Versand in Portionen.

| Schritt | Ergebnis |
|---|---|
| Stack | `app`, `db`, `mailpit` healthy; `/healthz` 200; Log nennt den MCP-Endpunkt, keine Warnung „Passkeys sind aus“ |
| Erster Verwalter | `newsletter benutzer anlegen` gibt den Einrichtungslink aus; Passkey auf einem virtuellen Gerät (Chromium, CDP WebAuthn) eingerichtet; zweites Öffnen des Links wird abgewiesen; Abmelden und Anmelden mit dem Passkey |
| Assistent verbinden | OAuth: Registrierung, Anmeldeseite, Passkey, Token; alle 9 Werkzeuge sichtbar |
| Import (Remote-MCP) | Probelauf speicherte nichts; mit Code gespeichert: 9 angemeldet (8 + 1 ohne Bestätigungszeit; Duplikat mit Leerzeichen und Großschreibung zählt einmal), 2 abgemeldet, 1 bereinigt |
| Website | 4 Leser melden sich an (1 über die Seite im Browser, 3 über `/api/anmelden`), bestätigen, bekommen die Willkommens-Mail |
| Abmeldung | über die Seite (Link der Willkommens-Mail) und per One-Click (`List-Unsubscribe-Post`) |
| Newsletter | Entwurf per Assistent; Freigabe ohne Test-Mail abgelehnt; Test-Mail an die Prüfadresse nennt „11 angemeldete Empfänger“ und den Freigabe-Code |
| Versand | 11 Empfänger, Grenze 4 je Minute: nach 2 s 4 Mails, nach 64 s 8, nach 124 s 11; nie mehr als 4 in 58 s; Zustand `done`; Rückmeldung „Versand abgeschlossen“ kam; zweite Freigabe derselben Fassung abgelehnt, keine Doppel-Mails |
| Empfänger | Alle Abonnenten (Import und Website) bekamen ihn; Abgemeldete, Bereinigte und die Prüfadresse nicht |

Beobachtungen (keine Fehler):

- **Leser-IP:** Bei den Anmeldungen mit `X-Forwarded-For` steht die gemeldete Adresse in `contacts.signup_ip`. Die
  Anmeldung im Browser ohne Proxy trägt `172.18.0.1` (Gateway des Docker-Netzes): so sieht es ohne Proxy aus. Auf dem
  Server muss der Reverse-Proxy die Kopfzeile setzen und `NEWSLETTER_TRUSTED_PROXIES` stimmen (Schritt 4 der Anleitung),
  sonst steht überall die Adresse des Proxys. Das ist die Prüfung 4 in Schritt 5 der Anleitung.
- **Tempo:** Mit den Voreinstellungen (`NEWSLETTER_SEND_PER_MINUTE=10`) gehen 500 Mails in rund 50 Minuten raus. Das ist
  gewollt; Linos Absender kann das ändern, wenn der Postausgang mehr zulässt.
- **Nur Mac:** Docker Desktop teilt `/var/folders` nicht mit Containern; das Skript legt seine Hilfsdateien deshalb unter
  `target/` an. Auf dem Server ist das ohne Belang.

## Bilder

Hier prüfen: Wortlaut, Lesbarkeit, hell und dunkel. Alle Seiten der Verwaltung gibt es zusätzlich als Handy-Bilder in
[bilder/verwaltung](bilder/verwaltung/).

### Verwalter und Assistent

| Einrichtung des ersten Verwalters (Link vom Server) | Anmeldung mit Passkey | Assistent verbinden |
|---|---|---|
| ![](bilder/gesamtprobe/01-einrichten.png) | ![](bilder/gesamtprobe/02-anmelden.png) | ![](bilder/gesamtprobe/03-assistent-verbinden.png) |

### Website der Leser

| Anmelden (ausgefüllt) | „Bitte prüfen Sie Ihr Postfach“ | Bestätigen |
|---|---|---|
| ![](bilder/gesamtprobe/04-anmelden-ausgefuellt.png) | ![](bilder/gesamtprobe/05-anmelden-danke.png) | ![](bilder/gesamtprobe/06-bestaetigen.png) |

| „Sie sind angemeldet“ | Abbestellen | „Sie sind abgemeldet“ |
|---|---|---|
| ![](bilder/gesamtprobe/07-bestaetigt.png) | ![](bilder/gesamtprobe/08-abmelden.png) | ![](bilder/gesamtprobe/09-abgemeldet.png) |

### Mails in Mailpit

Hier prüfen: Absender, Betreff, Kasten der Test-Mail mit Empfängerzahl und Freigabe-Code, Fußzeile.

| Test-Mail (hell) | Test-Mail (dunkel) |
|---|---|
| ![](bilder/gesamtprobe/10-mailpit-test-mail-hell.png) | ![](bilder/gesamtprobe/10-mailpit-test-mail-dunkel.png) |

| Postfach nach dem Versand (hell) | Postfach nach dem Versand (dunkel) |
|---|---|
| ![](bilder/gesamtprobe/12-mailpit-postfach-hell.png) | ![](bilder/gesamtprobe/12-mailpit-postfach-dunkel.png) |

| Newsletter an einen Leser (hell) | Newsletter an einen Leser (dunkel) |
|---|---|
| ![](bilder/gesamtprobe/13-mailpit-newsletter-hell.png) | ![](bilder/gesamtprobe/13-mailpit-newsletter-dunkel.png) |

| Rückmeldung nach dem Versand (hell) | Rückmeldung nach dem Versand (dunkel) |
|---|---|
| ![](bilder/gesamtprobe/14-mailpit-rueckmeldung-hell.png) | ![](bilder/gesamtprobe/14-mailpit-rueckmeldung-dunkel.png) |

### Verwaltung

Versand läuft (4 von 11 zugestellt, „Anhalten“ möglich) und danach fertig:

| Während des Versands | Fertig verschickt |
|---|---|
| ![](bilder/gesamtprobe/11-versand-laeuft.png) | ![](bilder/gesamtprobe/23-verwaltung-versand-bericht-hell.png) |

| | Hell | Dunkel |
|---|---|---|
| Übersicht | ![](bilder/gesamtprobe/20-verwaltung-uebersicht-hell.png) | ![](bilder/gesamtprobe/20-verwaltung-uebersicht-dunkel.png) |
| Empfänger | ![](bilder/gesamtprobe/21-verwaltung-empfaenger-hell.png) | ![](bilder/gesamtprobe/21-verwaltung-empfaenger-dunkel.png) |
| Versände | ![](bilder/gesamtprobe/22-verwaltung-versaende-hell.png) | ![](bilder/gesamtprobe/22-verwaltung-versaende-dunkel.png) |
| Import | ![](bilder/gesamtprobe/24-verwaltung-import-hell.png) | ![](bilder/gesamtprobe/24-verwaltung-import-dunkel.png) |
| Personen & Rechte | ![](bilder/gesamtprobe/25-verwaltung-personen-hell.png) | ![](bilder/gesamtprobe/25-verwaltung-personen-dunkel.png) |
| Einstellungen | ![](bilder/gesamtprobe/26-verwaltung-einstellungen-hell.png) | ![](bilder/gesamtprobe/26-verwaltung-einstellungen-dunkel.png) |

Übersicht auf dem Handy: ![](bilder/gesamtprobe/27-verwaltung-uebersicht-handy.png)

## Checkliste für Linos Einrichtung am Mo 7.12. (Karte E2CEA4FC)

Reihenfolge wie in der [Deploy-Anleitung](deploy-anleitung.md); die Nummern sind ihre Schritte. Haken setzen, wenn es
stimmt. Bis Schritt 6 geht keine Mail hinaus (Mailpit).

**Vorher bereithalten**

- [ ] Öffentliche Adresse mit DNS-Eintrag und TLS (https, mit Namen: Passkeys gehen nicht mit IP oder `http://`)
- [ ] Postausgang: Host, Port, Zugang, TLS-Art, Mengengrenzen; SPF und DKIM der Absenderdomain
- [ ] Absenderadresse und -name, Prüfadresse für Test-Mails, Adresse für die Rückmeldung
- [ ] Mailchimp-Export (angemeldet, abgemeldet, bereinigt) als CSV, außerhalb des Repos
- [ ] Gerät mit Passkey (Fingerabdruck, Gesicht oder PIN) für den ersten Verwalter, ein zweites als Reserve

**Auf dem Server**

- [ ] 1 Abbild bauen, Stand merken (`git rev-parse --short HEAD`)
- [ ] 2 `deploy/.env` (Rechte 600) mit zufälligen Datenbank-Passwörtern, `NEWSLETTER_PUBLIC_URL` mit `https://`,
      `NEWSLETTER_MCP_HTTP=an`, `NEWSLETTER_MCP_TEST_ADDRESSES`, `NEWSLETTER_REPORT_TO`; für den Probelauf Mailpit
      (`SMTP_HOST=mailpit`, `SMTP_TLS=none`)
- [ ] 3 `C up -d`: `C ps` zeigt app, db, mailpit „healthy“, `C logs app` ohne Fehler und ohne „Passkeys sind aus“,
      `/healthz` 200
- [ ] 4 Reverse-Proxy setzt `X-Forwarded-For`, `NEWSLETTER_TRUSTED_PROXIES` eingetragen, `C up -d app`
- [ ] 5 Durchklicken mit einer erfundenen Adresse: Anmeldeseite am Rechner und Handy; Bestätigungs-Mail in Mailpit, Link
      zeigt auf die öffentliche Adresse; bestätigen; Willkommens-Mail; **Leser-IP in der Datenbank ist die eigene
      öffentliche IP, nicht die des Proxys**; Abmelden über den Link
- [ ] 6 Ersten Verwalter anlegen (`newsletter benutzer anlegen`), Link innerhalb 60 Minuten auf dem eigenen Gerät
      öffnen, Passkey einrichten, unter „Konto“ gleich einen zweiten anlegen
- [ ] 6 Assistent anbinden: `curl` auf `/mcp` gibt 401 mit `WWW-Authenticate`, Connector eintragen, mit Passkey
      verbinden; im Chat Entwurf → Test-Mail (Kasten mit Empfängerzahl und Code) → nicht freigeben, solange nicht
      umgestellt ist
- [ ] 7 Auf den echten Postausgang umstellen (Probedaten verwerfen: `C down -v`, nur solange keine echten Kontakte da
      sind), `C up -d app db`; mit der eigenen Adresse anmelden, bestätigen, abmelden: Mail kommt an, nicht im Spam,
      SPF und DKIM „pass“; eine Test-Mail über den Assistenten an die Prüfadresse
- [ ] 8 Sicherung ziehen, dann Mailchimp-Import: erst Probelauf (Zahlen mit Mailchimp vergleichen), dann speichern;
      danach Dateien vom Server löschen
- [ ] 9 Sicherung täglich einplanen (cron), verschlüsselt und außerhalb des Servers aufbewahren

**Vor dem ersten echten Versand**

- [ ] Test-Mail gelesen (auch am Handy), Fotos nur als `https://`-Link (Stufe 1)
- [ ] Mengengrenzen zum Postausgang passend (Voreinstellung 10 je Minute: 500 Mails brauchen rund 50 Minuten)
- [ ] Freigabe nur mit dem Code aus der letzten Test-Mail; „anhalten“ ist im Chat und in der Verwaltung möglich
- [ ] Nach dem Versand: Rückmeldung per Mail und Bericht prüfen, Abmeldungen und nicht erreichbare Adressen ansehen

**Rückweg:** siehe Abschnitt „Rückweg“ der Deploy-Anleitung (Stack anhalten, Assistent abschalten, Versand anhalten,
Sicherung einspielen).

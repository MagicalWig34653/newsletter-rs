# Gesamtprobe erste Stufe

Ein Lauf des ganzen Ablaufs vom ersten Verwalter bis zum Versand, lokal mit Docker Compose, MariaDB und Mailpit. Nur
erfundene Adressen unter `example.test`, es ging keine Mail hinaus. Wiederholbar mit `make gesamtprobe`
(`GESAMTPROBE_TAG=sha-<kurz>` für einen anderen Stand).

**Die Checkliste für die Einrichtung am Mo 7.12. steht nur in der [Deploy-Anleitung](deploy-anleitung.md#checkliste-mo-712).**
Dieses Protokoll zeigt, dass die Schritte darin auf dem Stand von `main` funktionieren, und was man dabei sieht.

## Stand und Grenzen

| | |
|---|---|
| Geprobtes Programm | `main` **`74dc8c6`** (enthält PR #11 bis #19, `setup.sh`/`settings.sh`, PHP-Bibliothek, Swarm-Host-Port und die überarbeitete Verwaltungsoberfläche). Alle Bilder in diesem Protokoll gehören zu diesem Lauf. Ältere Bilder (Stände `b7ae6f0`, `355aec3`, `eb85393`) sind überholt |
| Abbild | `ghcr.io/magicalwig34653/newsletter-rs:sha-74dc8c6` aus GHCR (von der CI gebaut), `linux/arm64`, Digest `sha256:4c56875e9fee4f83f4af81204ace42318b8a175bbb7e94ecfbd4df66df3e7c50` |
| Skripte | Zweig `k5/gesamtprobe-stufe1` (enthält `main` `74dc8c6`, am Programm nichts geändert); `make gesamtprobe` ohne Angabe nimmt den Tag von `origin/main` |
| Betriebsdateien | `deploy/compose/compose.yaml` und `.env` nach `.env.example`; abweichend nur Mailpit statt Postausgang, Versandtakt 4 je Minute, Docker-Netze als vertrauenswürdiger Proxy |
| Mitschnitt | [`abnahme/gesamtprobe-ablauf.md`](abnahme/gesamtprobe-ablauf.md) (Zeiten, Zahlen, Assistenten-Gespräch wörtlich) |

- **Website-Anbindung mit Schlüssel und Turnstile** (`sdk/php`, `NEWSLETTER_WEBSITE_KEY`) ist in dieser Probe aus (leer);
  sie ist durch `tests/e2e.rs` und `sdk/php/tests` abgedeckt. Die Leserseiten des Programms selbst sind hier durchgespielt.
- **Compose, nicht Swarm.** Der Regelweg am Montag ist laut Anleitung der Swarm. Der Stack ist hier nicht gelaufen
  (`make smoke-swarm` und die CI prüfen ihn). Ebenfalls nicht geprüft: Routing Mesh mit Netz `ingress` und die Sperre
  des Ports 38090; beides hat eigene Haken in der Checkliste. Programm, Umgebung, Import, Assistent und Versand sind in beiden Wegen
  dieselben; Unterschiede sind nur Secrets, Reverse-Proxy und `update.sh`.
- **Kein echter Postausgang, keine echte Domain.** Passkeys laufen mit einem virtuellen Authenticator auf `localhost`.
  SPF/DKIM, Zustellbarkeit, TLS und der echte Reverse-Proxy sind **nicht** geprüft; das bleibt in der Checkliste.
- **Lücken auf diesem Stand:** keine bekannte Funktionslücke für die erste Stufe. Alles aus der Anleitung bis zum
  Versand ist durchlaufen; offen sind nur die oben genannten Dinge, die lokal nicht prüfbar sind.
- **Log des Programms:** in diesem Lauf keine WARN- und keine ERROR-Zeile. (Ein früherer Lauf auf `355aec3` hatte zwei
  sqlx-Warnungen „slow statement“ bei kalter Datenbank; sie traten nicht wieder auf.)

## Ergebnis

Alle Schritte grün (Lauf 05.12.2026 auf `74dc8c6`, 161 s). Mitschnitt: [`abnahme/gesamtprobe-ablauf.md`](abnahme/gesamtprobe-ablauf.md).

1. Stack gesund (`/health`, `/ready`), Log ohne Warnung zu Passkeys.
2. Erster Verwalter per Einrichtungslink (60 Minuten, einmalig; zweites Öffnen wird abgewiesen), Passkey, Abmelden/Anmelden.
3. Assistent per OAuth verbunden (Passkey bestätigt); alle Werkzeuge sichtbar.
4. ZIP-Import über die Verwaltung: Probelauf (nichts gespeichert), Import, Fehlerfall; Weg B auf dem Server: zweiter Probelauf meldet 0 neu.
5. Website: fünf Leser melden sich an, bestätigen, drei melden sich ab (Link-Seite und One-Click aus dem Mailkopf).
   Die Leser-IP stimmt mit dem Proxy-Kopf überein (Anmeldungen mit `X-Forwarded-For` tragen `198.51.100.41` und
   `.42`). Anmeldungen ohne diesen Kopf, hier die drei aus dem Browser, tragen `172.18.0.1`, die Adresse des Docker-Gateways: so
   verhält sich ein Zugriff ohne Proxy, deshalb ist der Proxy mit Kopf der Weg am Server (Checkliste, Durchklicken).
6. Newsletter über den Assistenten, Test-Mail an die Prüfadresse, Freigabe nur mit dem Code daraus.
7. Versand in Portionen: höchstens 4 Mails je Minute, 11 Empfänger in 120 s; Abgemeldete, Bereinigte und Prüfadresse bekommen nichts.
8. Rückmeldung nach dem Versand; zweite Freigabe derselben Fassung wird abgelehnt.
9. Schutz in der Verwaltung: ohne Test-Mail oder mit falschem Code geht nichts raus.

## Bilder

Alle Bilder liegen in `docs/bilder/gesamtprobe/`. „Hier prüfen“ sagt, worauf man schauen soll.

### Verwalter und Assistent

![Einrichten](bilder/gesamtprobe/01-einrichten.png)
![Anmelden](bilder/gesamtprobe/02-anmelden.png)
![Assistent verbinden](bilder/gesamtprobe/03-assistent-verbinden.png)

*01–03.* Hier prüfen: Seite für den Einrichtungslink, Anmeldung mit Passkey, Freigabe der Assistenten-Verbindung mit
Passkey.

### Import mit ZIP (Deploy-Anleitung, Schritt 8, Weg A)

![Import leer](bilder/gesamtprobe/30-import-leer.png)
![Probelauf](bilder/gesamtprobe/31-import-probelauf.png)
![Probelauf Handy](bilder/gesamtprobe/31-import-probelauf-handy.png)
![Probelauf dunkel](bilder/gesamtprobe/31-import-probelauf-dunkel.png)
![Import ausgeführt](bilder/gesamtprobe/32-import-erfolg.png)
![ZIP nicht erkannt](bilder/gesamtprobe/33-import-fehler.png)

*30–33.* Hier prüfen: Das ZIP wird unentpackt gewählt; der Probelauf sagt „Es wurde nichts gespeichert“ und zeigt je
Status die Zahlen (13 gelesen, 12 neu: 9 angemeldet, 2 abgemeldet, 1 „Nicht mehr erreichbar“; 1 doppelt, 0 übersprungen) sowie „Nicht übernommen“ (nonsubscribed,
SMS); nach „Import ausführen“ steht „Import ausgeführt und gespeichert.“ in Grün. Die Zahlen müssen am Montag zu den
Notizen aus Mailchimp passen. Nach dem Probelauf sind „Probelauf“ und „Import ausführen“ beide aktiv (Bild 31, auch Handy und dunkel); nach dem Import
ist „Import ausführen“ sichtbar gesperrt (ausgegraut, „Probelauf“ hervorgehoben) und ein Hinweis nennt, dass dafür ein neuer Probelauf nötig ist (Bild 32). Das ZIP mit unbekannter Datei bricht mit verständlicher Meldung ab.

### Leserseiten (Desktop hell, dunkel, Handy)

![Anmelden](bilder/gesamtprobe/04-anmelden-ausgefuellt.png)
![Anmelden dunkel](bilder/gesamtprobe/04-anmelden-ausgefuellt-dunkel.png)
![Anmelden Handy](bilder/gesamtprobe/04-anmelden-ausgefuellt-handy.png)
![Danke](bilder/gesamtprobe/05-anmelden-danke.png)
![Danke Handy](bilder/gesamtprobe/05-anmelden-danke-handy.png)
![Bestätigen](bilder/gesamtprobe/06-bestaetigen.png)
![Bestätigen Handy](bilder/gesamtprobe/06-bestaetigen-handy.png)
![Bestätigt](bilder/gesamtprobe/07-bestaetigt.png)
![Bestätigt Handy](bilder/gesamtprobe/07-bestaetigt-handy.png)
![Abmelden](bilder/gesamtprobe/08-abmelden.png)
![Abmelden Handy](bilder/gesamtprobe/08-abmelden-handy.png)
![Abgemeldet](bilder/gesamtprobe/09-abgemeldet.png)
![Abgemeldet Handy](bilder/gesamtprobe/09-abgemeldet-handy.png)

*04–09 (weitere Varianten `-dunkel` liegen im Ordner).* Hier prüfen: Absender „Beispielpraxis“, Akzentfarbe, Einwilligungstext,
nach Bestätigung eine klare Erfolgsseite, Abmeldung mit zwei Schritten; am Handy nichts abgeschnitten.

### Mails in Mailpit (nur hell: Mailpit zeigt Mails ohnehin eigenständig)

![Test-Mail](bilder/gesamtprobe/10-mailpit-test-mail-hell.png)
![Versand läuft](bilder/gesamtprobe/11-versand-laeuft.png)
![Postfach](bilder/gesamtprobe/12-mailpit-postfach-hell.png)
![Newsletter](bilder/gesamtprobe/13-mailpit-newsletter-hell.png)
![Rückmeldung](bilder/gesamtprobe/14-mailpit-rueckmeldung-hell.png)

*10–14.* Hier prüfen: gelber Kasten „TEST-MAIL – nur zur Prüfung“ mit Empfängerzahl und Freigabe-Code, Betreff mit „[Test]“; Newsletter mit Abmeldelink; Rückmeldung
mit „Gesendet: 11 von 11“, Übersprungen und Nicht erreichbar. Das Dunkel dieser Mails hängt vom Mailprogramm ab und ist hier bewusst nicht gezeigt.

### Verwaltung

![Übersicht](bilder/gesamtprobe/20-verwaltung-uebersicht-hell.png)
![Empfänger](bilder/gesamtprobe/21-verwaltung-empfaenger-hell.png)
![Versände](bilder/gesamtprobe/22-verwaltung-versaende-hell.png)
![Versandbericht](bilder/gesamtprobe/23-verwaltung-versand-bericht-hell.png)
![Personen](bilder/gesamtprobe/25-verwaltung-personen-hell.png)
![Einstellungen](bilder/gesamtprobe/26-verwaltung-einstellungen-hell.png)
![Übersicht Handy](bilder/gesamtprobe/27-verwaltung-uebersicht-handy.png)
![Versand Handy](bilder/gesamtprobe/28-verwaltung-versand-handy.png)

*20–28 (dunkel jeweils `-dunkel`).* Hier prüfen: Zahlen stimmen mit dem Import überein (11 Empfänger nach Abmeldungen);
im Versandbericht stehen Zustellungen und Fehler; Einstellungen zeigen Absender und Grenzen.

### Schutzfunktionen

![Ohne Test-Mail](bilder/gesamtprobe/40-schutz-ohne-test-mail.png)
![Falscher Code](bilder/gesamtprobe/41-schutz-falscher-code.png)

*40–41.* Hier prüfen: Ohne Test-Mail ist „Freigeben und versenden“ gesperrt, das Codefeld inaktiv mit Erklärung; mit
falschem Code erscheint „Der Freigabe-Code passt nicht … Noch 4 Versuche möglich“ und der Entwurf bleibt Entwurf.

## Nicht in diesem Protokoll

Nichts davon wurde erfunden oder weggelassen, nur lokal nicht prüfbar: echter Postausgang, SPF/DKIM, TLS und
Reverse-Proxy auf der echten Domain, Swarm-Rollout, echter Mailchimp-Export. Dafür ist die Checkliste in der Anleitung.

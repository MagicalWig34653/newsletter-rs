<h1 align="center">Newsletter</h1>

<p align="center">
  <b>Newsletter vom eigenen Server verschicken.</b><br>
  Die Adressen Ihrer Leser bleiben in Ihrer Datenbank, nicht in einer fremden Cloud.
</p>

<p align="center">
  <a href="#schnellstart">Schnellstart</a> ·
  <a href="docs/HANDBUCH.md">Handbuch (englisch)</a> ·
  <a href="CHANGELOG.md">Änderungen</a> ·
  <a href="README.md">English</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/readme/overview-dark.webp">
  <img alt="Übersicht mit Empfängern, Anmeldungen und letztem Versand" src="docs/bilder/readme/overview-light.webp">
</picture>

## Was es kann

- **Saubere Anmeldung.** Double-Opt-in, ein gespeicherter Nachweis jeder Einwilligung und Abmelden mit einem Klick
  direkt im Mail-Programm.
- **Mehrere Newsletter in einer Installation.** Jeder mit eigenen Lesern, eigenem Team, eigener Farbe und eigener
  Anmeldeseite. Rechte werden je Person vergeben.
- **Formulare für Ihre Website.** In der Verwaltung anlegen und den Code einbauen, oder die Website mit der
  PHP-Bibliothek verbinden.
- **Schreiben ohne HTML.** Mails aus Bausteinen bauen, mit Vorlagen und eigenen Bildern, oder eine fertige Mail
  einfügen.
- **Sicher versenden.** Jeder Newsletter braucht eine Test-Mail und den Code daraus, bevor er rausgeht. Planen,
  anhalten und fortsetzen.
- **Mails, die ankommen.** Mit Ihrem eigenen SMTP-Server. SPF, DKIM, DMARC und MX stehen fertig zum Kopieren da und
  werden live geprüft.
- **Umzug von Mailchimp.** Export-Dateien hochladen, Probelauf ansehen, dann importieren. Dabei geht keine Mail raus.
- **Mit KI-Assistenten.** Claude und andere MCP-Programme können entwerfen, testen und berichten. Zum Verschicken
  braucht es den Code aus Ihrer Test-Mail.
- **Passkeys oder Passwort**, letzteres mit zweitem Schritt. Hell und dunkel, am Handy und am Rechner.

Verwaltung und Leserseiten gibt es derzeit nur auf Deutsch.

## Schnellstart

Sie brauchen einen Linux-Server (amd64 oder arm64) mit Docker Compose und Bash ab 4.4 und eine Domain mit HTTPS davor.

```sh
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git newsletter
cd newsletter
deploy/compose/setup.sh        # fragt nach Adresse und Ihrer E-Mail und startet alles
deploy/compose/healthcheck.sh  # zeigt Zustand und Version
```

Installiert wird das neueste Release. Öffnen Sie den Link, den die Einrichtung ausgibt, legen Sie Ihren Passkey an und
tragen Sie unter „Mailserver“ Ihren Postausgang ein. Bis dahin geht keine Mail raus. Zum Ausprobieren ist ein
Test-Postfach (Mailpit) dabei, das alle Mails bei sich behält; wie man es anschließt, steht in der
[Deploy-Anleitung](docs/deploy-anleitung.md).

Mit Docker Swarm nehmen Sie `deploy/swarm/setup.sh`. Jeder Schritt, Updates und der Weg zurück stehen in der
Deploy-Anleitung.

## Mitmachen und Sicherheit

Fehler und Ideen gern als [Issue](https://github.com/MagicalWig34653/newsletter-rs/issues), Hinweise zum Code in
[CONTRIBUTING.md](CONTRIBUTING.md). Sicherheitsprobleme bitte
[vertraulich melden](https://github.com/MagicalWig34653/newsletter-rs/security/advisories/new), nicht öffentlich
([SECURITY.md](SECURITY.md)).

## Lizenz

[AGPL-3.0-or-later](LICENSE), ausgenommen die PHP-Bibliothek in `sdk/php`, die unter [MIT](sdk/php/LICENSE) bleibt.
Sie dürfen das Programm frei nutzen, ändern und weitergeben. Wer eine geänderte Fassung anderen anbietet, auch nur
über das Netz, muss den Quelltext mitgeben. Versionen bis 1.0.0 sind unter MIT erschienen.

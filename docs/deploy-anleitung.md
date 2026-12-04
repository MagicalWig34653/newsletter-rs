# Deploy-Anleitung

Für die erste Einrichtung auf dem Server. Erst läuft alles gegen den Testmailserver Mailpit (es geht keine
Mail raus), danach wird auf den echten Postausgang umgestellt. Hintergründe stehen in der
[README](../README.md#betrieb), offene Entscheidungen im
[Konzept, Abschnitt 6](konzept/technisches-konzept.md).

Diese Anleitung nutzt **Docker Compose auf einem Host** mit einer Umgebungsdatei (Rechte `600`). Einen
Swarm-Stack und Swarm-Secrets gibt es noch nicht. Läuft der vorhandene Reverse-Proxy selbst als Container, erreicht
er `127.0.0.1` des Hosts nicht: dann `app` in einer eigenen Override-Datei zusätzlich in das Netz des Proxys hängen
und in `NEWSLETTER_TRUSTED_PROXIES` dieses Netz eintragen (nur, wenn darin außer dem Proxy niemand Fremdes ist).
Es darf immer nur **eine Instanz** von `app` laufen.

## Vorher klären

| Was | Wofür |
|---|---|
| Öffentliche Adresse mit DNS-Eintrag und TLS-Zertifikat | steht in jedem Bestätigungs- und Abmeldelink; nach dem ersten Versand nicht mehr ändern |
| Postausgang: Host, Port, Zugang, Mengengrenzen, TLS-Art | Versand; dazu SPF und DKIM für die Absenderdomain |
| Absenderadresse und Absendername | Kopf jeder Mail |
| Adresse für Test-Mails und für die Rückmeldung | Assistent und Bericht nach dem Versand |
| Reverse-Proxy auf dem Server | TLS und echte Leser-IP |

## 1. Programm auf den Server bringen

Es gibt noch kein veröffentlichtes Abbild; es wird auf dem Server aus dem Repo gebaut (Docker mit Compose).

```sh
git clone https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter/repo
cd /srv/newsletter/repo
git rev-parse --short HEAD                       # Stand merken, z. B. für den Rückweg
docker build -t newsletter-rs:$(git rev-parse --short HEAD) .
```

## 2. Umgebungsdatei anlegen

```sh
cp deploy/beispiel.env deploy/.env && chmod 600 deploy/.env
openssl rand -hex 24                             # je einmal für die beiden Datenbank-Passwörter
C() { docker compose --env-file deploy/.env -f deploy/compose.beispiel.yml "$@"; }
```

`deploy/.env` bleibt auf dem Server (steht in `.gitignore`). Einzutragen:

| Variable | Pflicht | Bedeutung |
|---|---|---|
| `NEWSLETTER_IMAGE` | ja | das gebaute Abbild mit festem Tag |
| `NEWSLETTER_PLATFORM` | ja | Plattform des Servers (`linux/amd64` oder `linux/arm64`) |
| `NEWSLETTER_PORT` | | Port auf `127.0.0.1` für den Proxy |
| `MAILPIT_UI_PORT`, `COMPOSE_PROJECT_NAME` | | nur bei Bedarf ändern: Port der Mailpit-Oberfläche, Name des Stacks (bestimmt auch den Netznamen) |
| `MARIADB_DATABASE`, `MARIADB_USER` | | Datenbank und Nutzer |
| `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD` | ja | nur Buchstaben und Ziffern |
| `NEWSLETTER_PUBLIC_URL` | ja | öffentliche Adresse mit `https://`; nur Anfragen von diesem Ursprung werden angenommen |
| `NEWSLETTER_SENDER_NAME`, `NEWSLETTER_ACCENT_COLOR`, `NEWSLETTER_TOPIC`, `NEWSLETTER_CONSENT_VERSION` | | Name, Farbe, Texte, Stand des Einwilligungstexts |
| `NEWSLETTER_TRUSTED_PROXIES` | | Adresse, von der der Proxy beim Programm ankommt (Schritt 4) |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS` | | Postausgang; für den Probelauf Mailpit aus dem Stack lassen |
| `SMTP_TLS` | | Probelauf mit Mailpit: `none`. Echtbetrieb: `required` (STARTTLS) oder `wrapper` (Port 465; unbedingt eintragen, sonst gilt `required`) |
| `SMTP_FROM` | ja | Absenderadresse |
| `NEWSLETTER_SEND_PER_MINUTE`, `_PER_HOUR`, `_PER_DAY` | | Grenzen des Postausgangs |
| `NEWSLETTER_REPORT_TO` | | Rückmeldung nach dem Versand; leer = keine Mail |
| `NEWSLETTER_MCP_TEST_ADDRESSES` | | Prüfadressen; ohne Eintrag keine Test-Mail und damit keine Freigabe |
| `NEWSLETTER_MCP_IMPORT_DIR` | | Import-Ordner im Container; leer = Import über den Assistenten aus |
| `NEWSLETTER_FOTO_QUELLEN` | | Ursprung der Download-Links von Chat-Anhängen (z. B. `https://chat.example.test`); leer = Fotos aus dem Chat aus |
| `NEWSLETTER_MCP_HTTP` | | `an` schaltet den öffentlichen Assistenten-Zugang `/mcp` mit OAuth ein (Schritt 6); leer oder `aus` = kein Zugang. Braucht `https://` in `NEWSLETTER_PUBLIC_URL` |
| `NEWSLETTER_PASSKEY_RP_ID` / `NEWSLETTER_PASSKEY_ORIGIN` | | Nur nötig, wenn die Verwaltung nicht unter `NEWSLETTER_PUBLIC_URL` läuft. Passkeys brauchen `https://` und einen Namen (keine IP-Adresse) |
| `RUST_LOG` | | Umfang des Protokolls |

## 3. Starten und prüfen (Probelauf mit Mailpit)

```sh
C up -d
C ps                                             # app, db, mailpit: healthy
C logs app                                       # keine Fehler
curl -i http://127.0.0.1:<NEWSLETTER_PORT>/healthz   # 200
```

Beim Start legt das Programm seine Tabellen selbst an. Die Oberfläche von Mailpit ist nur lokal erreichbar:
vom eigenen Rechner `ssh -L 8025:127.0.0.1:8025 <server>`, dann `http://127.0.0.1:8025`.

## 4. Reverse-Proxy

Der Proxy leitet die öffentliche Adresse auf `127.0.0.1:<NEWSLETTER_PORT>` weiter und setzt `X-Forwarded-For`
(Caddy von selbst; nginx: `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`). Dann in
`NEWSLETTER_TRUSTED_PROXIES` die Adresse eintragen, von der der Proxy ankommt, meist das Gateway:

```sh
docker network inspect newsletter_default --format '{{(index .IPAM.Config 0).Gateway}}'
C up -d app
```

## 5. Durchklicken

Mit einer erfundenen Adresse (`test1@example.test`), solange Mailpit eingestellt ist.

1. Öffentliche Adresse `/anmelden` öffnen, am Rechner und am Handy: Name und Farbe stimmen, Schloss im Browser.
2. Anmelden mit Haken: Die Seite dankt; in Mailpit liegt „Bitte bestätigen Sie …“, der Link zeigt auf die
   öffentliche Adresse.
3. Bestätigen: Seite „bestätigt“, in Mailpit die Willkommens-Mail.
4. Leser-IP prüfen, sie muss die eigene öffentliche IP sein, nicht die des Proxys:
   ```sh
   C exec -T db sh -c 'exec mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE" -e "SELECT signup_ip FROM contacts ORDER BY id DESC LIMIT 1"'
   ```
5. Abmelde-Link aus der Willkommens-Mail: abmelden, die Seite bestätigt es. Danach mit derselben Adresse neu
   anmelden und bestätigen (frühestens 15 Minuten nach der letzten Mail an diese Adresse) oder eine zweite
   Testadresse verwenden, damit es einen Empfänger gibt.
6. Assistent anbinden (Schritt 6), dann im Chat: Entwurf anlegen → Test-Mail (in Mailpit: Kasten mit
   Empfängerzahl und Freigabe-Code) → „an alle senden, Code …“ → Bericht. In Mailpit liegen der Newsletter
   und die Rückmeldung „Versand abgeschlossen“.

## 6. Assistent anbinden

Der Assistent erreicht den Newsletter öffentlich über HTTPS unter `<öffentliche Adresse>/mcp`, geschützt mit
OAuth (gleiche Bauart wie thermoctl). Jede Person meldet sich dabei mit ihrem eigenen Benutzer an; erlaubt ist
nur, was ihre Benutzergruppe darf (`assistent.lesen`, `assistent.versenden`; die Gruppe „Verwaltung“ hat beide).
Versendet wird weiterhin nur mit dem Freigabe-Code aus der Test-Mail. Der Reverse-Proxy braucht keine eigene
Regel: `/mcp`, `/oauth/…` und `/.well-known/…` gehen wie alle anderen Pfade an das Programm.

1. In `deploy/.env` `NEWSLETTER_MCP_HTTP=an` setzen, dann `C up -d app`. Im Log steht
   `MCP-Endpunkt: https://…/mcp (OAuth)`.
2. Benutzer anlegen, falls noch nicht geschehen (siehe [Verwaltung und Passkeys](#verwaltung-und-passkeys)):
   ```sh
   C exec -T app /usr/local/bin/newsletter benutzer anlegen --email <adresse> --name "<name>"
   ```
3. Schnellprobe vom eigenen Rechner:
   ```sh
   curl -i -X POST https://<öffentliche Adresse>/mcp -H 'content-type: application/json' \
     -d '{"jsonrpc":"2.0","id":1,"method":"ping"}'
   # erwartet: 401, Kopfzeile WWW-Authenticate: Bearer resource_metadata="https://…/.well-known/oauth-protected-resource/mcp"
   curl -s https://<öffentliche Adresse>/.well-known/oauth-protected-resource/mcp     # resource, authorization_servers
   curl -s https://<öffentliche Adresse>/.well-known/oauth-authorization-server       # issuer, authorize, token, register
   ```
4. Connector eintragen:
   - **Claude (claude.ai, Desktop, Handy):** Einstellungen → Connectors → eigenen Connector hinzufügen, URL
     `https://<öffentliche Adresse>/mcp`, ohne Client-ID und Secret. Beim Verbinden öffnet sich die Seite
     „Assistent verbinden“ des Newsletters.
   - **Claude Code:** `claude mcp add --transport http newsletter https://<öffentliche Adresse>/mcp`, danach
     `/mcp` aufrufen und `newsletter` anmelden.
   - **Todolino:** Connector mit derselben URL eintragen; die Anmeldung läuft genauso.
5. OAuth-Anmeldung: Auf der Seite „Assistent verbinden“ „Mit Passkey anmelden und verbinden“ wählen und den
   Passkey bestätigen (Fingerabdruck, Gesicht oder Geräte-PIN). Es gibt kein Passwort. Danach zeigt der
   Client die Werkzeuge (Entwurf, Test-Mail, Freigabe, Anhalten/Fortsetzen, Bericht, Liste, Import).

Eine Anmeldung gilt 30 Tage ab der letzten Nutzung (Zugriffs-Token 1 Stunde, wird automatisch erneuert).
Wer gesperrt wird oder das Recht verliert, kommt mit dem nächsten Aufruf nicht mehr hinein. Einzelne
Anmeldungen widerruft der Client über `/oauth/revoke`; ein wiederverwendetes Refresh-Token sperrt die
Anmeldung von selbst.

`newsletter mcp` (stdio) gibt es weiterhin, aber nur für lokale Tests; eine Anbindung per SSH ist nicht
vorgesehen.

### Verwaltung und Passkeys

Verwaltung (`<öffentliche Adresse>/verwaltung`) und Assistenten-Anmeldung gehen nur per Passkey; ein Passwort
gibt es nicht. Passkeys brauchen `https://` und einen Namen; bei einer IP-Adresse oder `http://` (außer
`localhost`) meldet das Programm beim Start „Passkeys sind aus“, und niemand kann sich anmelden.

1. Ersten Verwalter anlegen. Das Programm gibt einen Link aus, gültig 60 Minuten und nur einmal:
   ```sh
   C exec -T app /usr/local/bin/newsletter benutzer anlegen --email <adresse> --name "<name>"
   ```
2. Den Link auf dem Gerät öffnen, mit dem die Person sich künftig anmeldet, Gerätename eintragen und
   „Passkey einrichten“ wählen. Danach ist sie angemeldet.
3. Unter „Konto“ gleich einen zweiten Passkey anlegen (z. B. Handy oder Sicherheitsschlüssel). Der letzte
   Passkey lässt sich nicht entfernen.
4. Weitere Personen lädt man unter „Personen & Rechte“ ein; die Einladung gilt 48 Stunden. Hat jemand kein
   Gerät mehr mit Passkey, schickt ein Verwalter mit „Link für neuen Passkey“ einen neuen Link (48 Stunden),
   oder die Person fordert ihn auf der Anmeldeseite unter „Kein Passkey zur Hand?“ selbst an (60 Minuten).
5. Sperrt man sich ganz aus (kein Verwalter hat mehr einen Passkey), legt Schritt 1 mit derselben Adresse
   einen neuen Link an.

## 7. Auf den echten Postausgang umstellen

1. Probedaten verwerfen, solange noch keine echten Kontakte da sind. **Löscht die ganze Datenbank:**
   `C down -v`
2. In `deploy/.env` `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS`, `SMTP_TLS`, `SMTP_FROM` und die
   Mengengrenzen eintragen.
3. Nur Programm und Datenbank starten (ohne Mailpit): `C up -d app db`
4. Mit der eigenen Adresse anmelden, bestätigen, abmelden. Prüfen: Mail kommt an, nicht im Spam, in den
   Kopfzeilen SPF und DKIM „pass“.
5. Eine Test-Mail über den Assistenten an die Prüfadresse. Erst danach importieren.

## 8. Kontakte aus Mailchimp importieren

Der Import verschickt keine Mails. Erst der Probelauf (speichert nichts), Zahlen vergleichen, dann ausführen.
Vorher eine Sicherung ziehen (Schritt 9). Das Programm auf dem Server muss den ZIP-Import enthalten
(Schritt 10).

### Export in Mailchimp

1. **Zahlen notieren:** unter *Audience → All contacts* nach dem E-Mail-Status filtern und aufschreiben, wie
   viele *Subscribed*, *Unsubscribed* und *Cleaned* es sind. Damit wird der Probelauf verglichen.
2. *Audience* öffnen (bei mehreren Audiences oben die richtige wählen) → **Export audience** → im Fenster
   „Export all contacts?“ **Export CSV**.
3. Mailchimp meldet per Mail, wenn der Export fertig ist. Herunterladen unter *Audience → More options →
   Export history* → **Download** (30 Tage lang abrufbar).

Heraus kommt ein ZIP mit je einer CSV-Datei pro Status (`subscribed_…`, `unsubscribed_…`, `cleaned_…`,
gegebenenfalls `nonsubscribed_…`). **Nicht entpacken, nicht in Excel öffnen** (Excel ändert Trennzeichen und
Zeichensatz). Das ZIP nie ins Repo legen. Archivierte Kontakte exportiert Mailchimp getrennt; sie werden nicht
gebraucht. Quelle: [Mailchimp-Hilfe „View or export contacts“](https://mailchimp.com/help/view-export-contacts/).

### Weg A: in der Verwaltung hochladen (keine Datei auf dem Server)

*Verwaltung → Import* → bei **ZIP-Datei aus Mailchimp** das ZIP wählen → Zeitzone `Europe/Berlin` →
**Probelauf** → Zahlen vergleichen → **Import ausführen**.

### Weg B: auf dem Server

Datei vom eigenen Rechner nach `/srv/newsletter/import/mailchimp.zip` kopieren:

```sh
ssh <server> 'mkdir -p /srv/newsletter/import && chmod 755 /srv/newsletter/import'
scp ~/Downloads/<export>.zip <server>:/srv/newsletter/import/mailchimp.zip
ssh <server> 'chmod 644 /srv/newsletter/import/mailchimp.zip'   # der Nutzer im Container muss lesen können
```

Dann auf dem Server, in `/srv/newsletter/repo` und mit `C` aus Schritt 2:

```sh
C run --rm --no-deps -v /srv/newsletter/import:/import:ro app import mailchimp \
  --zip /import/mailchimp.zip --zeitzone Europe/Berlin     # Probelauf; speichern: --ausfuehren anhängen
```

### Probelauf: diese Zahlen werden erwartet

| Zeile im Bericht | Erwartet |
|---|---|
| letzte Zeile | „Trockenlauf – nichts gespeichert“ |
| Gelesene Zeilen, angemeldet / abgemeldet / bereinigt | die in Mailchimp notierten Zahlen *Subscribed* / *Unsubscribed* / *Cleaned* |
| Neu angelegt | Summe der drei, abzüglich Doppelte, Übersprungene und Adressen, die schon in der Datenbank stehen (eigene Testadresse aus Schritt 7) |
| Geändert | 0, höchstens die eigenen Testadressen |
| Nicht übernommen (Dateien im ZIP) | nur `nonsubscribed_…` (nie angemeldet) und SMS-Daten; fehlt die Zeile, ist auch gut |
| Übersprungene Zeilen | 0; sonst jede Zeile ansehen |
| Angemeldet ohne Bestätigungszeit | Anmeldungen ohne Double-Opt-in-Nachweis; bei vielen vor `--ausfuehren` klären |

Passt eine Zahl nicht, nicht ausführen. Bricht der Probelauf mit einer Meldung ab (fehlende Spalte,
unbekannte Datei im ZIP), ist nichts gespeichert; die Meldung nennt die Datei.

Nach dem echten Lauf denselben Befehl noch einmal ohne `--ausfuehren`: „Neu angelegt: 0“ und „Geändert: 0“.
Danach das ZIP löschen, auf dem Server (`rm /srv/newsletter/import/mailchimp.zip`) und auf dem eigenen Rechner.

**Zeitzone:** Die Zeitangaben im Export tragen keine Zeitzone, und Mailchimp dokumentiert sie nicht; nach
Berichten Dritter ist es die im Mailchimp-Konto eingestellte. Steht dort etwas anderes als Berlin, diese
angeben. Eine falsche Wahl verschiebt nur die gespeicherten Nachweiszeiten um die Stundendifferenz.

### Checkliste Mo 7.12.

- [ ] Server-Abbild mit ZIP-Import gebaut und gestartet (Schritt 10)
- [ ] In Mailchimp Subscribed / Unsubscribed / Cleaned notiert
- [ ] Audience exportiert, ZIP heruntergeladen, nicht entpackt
- [ ] Sicherung gezogen (Schritt 9)
- [ ] Probelauf: Zahlen stimmen mit der Notiz überein, 0 übersprungene Zeilen
- [ ] Import ausgeführt, zweiter Probelauf zeigt 0 neu und 0 geändert
- [ ] ZIP auf Server und Rechner gelöscht
- [ ] In Mailchimp bis zum Versand nichts mehr ändern, sonst neu exportieren und noch einmal importieren

## 9. Sicherung

```sh
C exec -T db sh -c 'exec mariadb-dump --single-transaction -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE"' \
  | gzip > /srv/newsletter/sicherung-$(date +%F).sql.gz
```

Das läuft nicht von selbst: ab dem echten Import täglich einplanen (z. B. per cron).
Enthält personenbezogene Daten: verschlüsselt und außerhalb des Servers aufbewahren.

## 10. Späteres Update

Erst sichern (Schritt 9), dann:

```sh
git pull --ff-only
docker build -t newsletter-rs:$(git rev-parse --short HEAD) .
# NEWSLETTER_IMAGE in deploy/.env auf den neuen Tag setzen
C up -d app
```

## Rückweg

**Erste Einrichtung geht schief:** `C stop` (Daten bleiben erhalten) und im Proxy den Eintrag entfernen. Das
bisherige Verfahren läuft unverändert weiter.

**Assistenten-Zugang abschalten:** `NEWSLETTER_MCP_HTTP` in `deploy/.env` leeren oder auf `aus` setzen, dann
`C up -d app`. `/mcp`, `/oauth/…` und die Metadaten antworten danach mit 404, bestehende Anmeldungen gelten
nicht mehr. Die OAuth-Tabellen bleiben stehen und stören ältere Abbilder nicht (Datenbankänderungen siehe unten).

**Laufender Versand mit Fehler:** im Chat „anhalten“, oder
`C exec -T app /usr/local/bin/newsletter campaign pause <Nummer>`. Schon verschickte Mails bleiben verschickt.

**Update geht schief:** Vor jedem Update sichern (Schritt 9). Datenbankänderungen gehen nur vorwärts, ein
älteres Abbild startet nicht gegen eine neuere Datenbank:

```sh
C stop app
# erst leeren, sonst bleiben Tabellen aus neueren Versionen stehen und das nächste Update scheitert
C exec -T db sh -c 'exec mariadb -uroot -p"$MARIADB_ROOT_PASSWORD" -e "DROP DATABASE \`$MARIADB_DATABASE\`; CREATE DATABASE \`$MARIADB_DATABASE\`"'
gunzip -c /srv/newsletter/sicherung-<datum>.sql.gz \
  | C exec -T db sh -c 'exec mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE"'
# NEWSLETTER_IMAGE in deploy/.env auf den vorherigen Tag setzen, dann:
C up -d app
```

Anmeldungen und Abmeldungen seit der Sicherung gehen dabei verloren; Abmeldungen aus diesem Zeitraum
vor dem nächsten Versand von Hand nachtragen.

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

Auf dem Rechner des Assistenten in `.mcp.json` (Zugang per SSH-Schlüssel, ohne Passwortabfrage):

```json
{"mcpServers": {"newsletter": {"command": "ssh", "args": [
  "<server>", "docker", "compose", "--env-file", "/srv/newsletter/repo/deploy/.env",
  "-f", "/srv/newsletter/repo/deploy/compose.beispiel.yml", "exec", "-T", "app",
  "/usr/local/bin/newsletter", "mcp"]}}}
```

Schnellprobe ohne Assistent (es muss eine Liste von Werkzeugen kommen):

```sh
echo '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' | ssh <server> docker compose \
  --env-file /srv/newsletter/repo/deploy/.env -f /srv/newsletter/repo/deploy/compose.beispiel.yml \
  exec -T app /usr/local/bin/newsletter mcp
```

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

Exportdateien in einen Ordner außerhalb des Repos legen. Erst der Probelauf (speichert nichts), Zahlen
ansehen, dann mit `--ausfuehren`. Vorher eine Sicherung ziehen.

```sh
mkdir -p /srv/newsletter/import && chmod 755 /srv/newsletter/import   # Dateien hineinlegen, chmod 644
C run --rm --no-deps -v /srv/newsletter/import:/import:ro app import mailchimp \
  --angemeldet /import/<datei> --abgemeldet /import/<datei> --bereinigt /import/<datei> \
  --zeitzone Europe/Berlin            # nach Prüfung zusätzlich: --ausfuehren
```

Der Ordner muss für den Nutzer im Container lesbar sein. Nach dem Import die Dateien vom Server löschen.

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

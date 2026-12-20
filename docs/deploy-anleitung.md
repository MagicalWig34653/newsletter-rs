# Deploy-Anleitung

Für die erste Einrichtung auf dem Server. Erst läuft alles gegen den Testmailserver Mailpit (es geht keine
Mail raus), danach wird auf den echten Postausgang umgestellt. Hintergründe stehen in der
[README](https://github.com/MagicalWig34653/newsletter-rs#betrieb), offene Entscheidungen im
[Konzept, Abschnitt 6](https://github.com/MagicalWig34653/newsletter-rs/blob/main/docs/konzept/technisches-konzept.md).

Es gibt zwei Wege, beide lesen dieselbe Umgebungsdatei `.env` im Projektordner (Rechte `600`):

- **Swarm** (Regelweg wie Todolino und Timetrack): Stack `deploy/swarm/stack.yaml`, Updates nur über
  `deploy/swarm/update.sh`, Geheimnisse als Swarm-Secrets, externe MariaDB. Siehe [Abschnitt Swarm](#swarm).
- **Docker Compose auf einem Host** ohne Swarm, mit eigener MariaDB und Mailpit: Schritte 1 bis 10 unten.

Die Schritte 5 bis 8 (Durchklicken, Assistent, echter Postausgang, Import) gelten für beide Wege; im Swarm statt
`C exec -T app …` den Befehl in der laufenden Replik ausführen (`docker exec $(docker ps -q -f name=newsletter_app) …`).

Für Compose: Läuft der vorhandene Reverse-Proxy selbst als Container, erreicht
er `127.0.0.1` des Hosts nicht: dann `app` in einer eigenen Override-Datei zusätzlich in das Netz des Proxys hängen
und das Netz in der Verwaltung unter „Server“ bei „Zusätzliche Proxys“ eintragen, falls es kein privates Netz ist
(private Netze gelten automatisch; nur eintragen, wenn darin außer dem Proxy niemand Fremdes ist).
Es darf immer nur **eine Instanz** von `app` laufen.

## Von null zum ersten Versand

Eine Seite in der Reihenfolge, in der es nacheinander geht (Swarm; Compose: `deploy/compose/…`).

1. **DNS:** Der Name der öffentlichen Adresse zeigt auf den Server.
2. **Dateien:** `git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter`
3. **Einrichten:** `sudo deploy/swarm/setup.sh` fragt Adresse, Datenbank und erste Person mit Zugang. Gibt es Datenbank und
   Benutzer noch nicht: in der Meldung zur Prüfung „Anlegen“ wählen (oder `--db-admin-user root --db-admin-password-file DATEI`).
4. **Proxy:** `proxy-nginx.conf` aus dem Projektordner übernehmen oder die genannten Zoraxy-Felder eintragen, dann das
   Zertifikat holen. Für große Importe in Zoraxy beim Ziel unter „Advanced Options“ den „Response Timeout“ auf
   600 Sekunden setzen. [Zoraxy-Einstellung](https://github.com/tobychui/zoraxy/blob/main/src/web/snippet/upstreams.html#L122-L142)
5. **Port sperren:** die Rückfrage bejahen (oder `sudo deploy/swarm/firewall.sh block`).
6. **Schlüssel wegsichern:** `schluessel-sichern.txt` in den Passwortspeicher übernehmen, dann die Datei löschen.
7. **Prüfen:** `sudo deploy/swarm/healthcheck.sh --setup` zeigt, was noch offen ist.
8. **Anmelden:** Einrichtungslink öffnen (60 Minuten gültig; neu: `deploy/swarm/admin.sh anlegen …`), Passkey anlegen, unter
   „Konto“ einen zweiten.
9. **Mailserver:** in der Verwaltung anlegen, SPF, DKIM und DMARC nach Anleitung des Mail-Anbieters einrichten und
   „Test-Mail an mich“ schicken. In den Kopfzeilen der Mail zeigt `dkim=pass` das Ergebnis der Signaturprüfung.
10. **Einstellungen:** Prüfadresse für Test-Mails und Empfänger des Versandberichts eintragen; Assistent unter „Server“ einschalten.
11. **Probelauf** (Schritt 5 unten), dann Kontakte importieren und den ersten Newsletter als Test an die Prüfadresse senden.

Die „Übersicht“ der Verwaltung zeigt unter „Noch offen“, was davon fehlt.

## Schnellweg: drei Befehle

Compose (alles in einem) oder Swarm (externe MariaDB) – beide mit Terminal-Oberfläche, ohne Terminal mit Optionen:

```sh
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter
deploy/compose/setup.sh        # oder deploy/swarm/setup.sh: zwei bzw. drei Fragen
deploy/compose/healthcheck.sh  # Zustand und Version
```

Im Dialog (whiptail) folgt vor dem Anlegen eine Übersicht: Jeder Eintrag lässt sich dort ändern, „Abbrechen“ legt
nichts an. Ohne whiptail bzw. dialog fragt das Skript Zeile für Zeile.

Danach im Browser den Link für den Passkey öffnen und unter *Mailserver* den Postausgang mit Absender anlegen. Die
Fragen und ihre Begründung: [deploy-fragen.md](https://github.com/MagicalWig34653/newsletter-rs/blob/main/docs/deploy-fragen.md). Weitere Skripte:
`update.sh` (Was ist neu, eine Bestätigung), `settings.sh`, `admin.sh`, nur Compose: `backup.sh`, `restore.sh`;
TLS-Proxy-Beispiel `deploy/proxy/nginx.conf.example`. Die ausführlichen Schritte stehen unten.

## Vorher klären

| Was | Wofür |
|---|---|
| Öffentliche Adresse mit DNS-Eintrag und TLS-Zertifikat | steht in jedem Bestätigungs- und Abmeldelink; nach dem ersten Versand nicht mehr ändern |
| Postausgang: Host, Port, Zugang, Mengengrenzen, TLS-Art | Versand; dazu SPF und DKIM für die Absenderdomain. Wird in der Verwaltung unter „Mailserver“ eingetragen, nicht in `.env` |
| Absenderadresse und Absendername | Kopf jeder Mail; je Mailserver in der Verwaltung |
| Adresse für Test-Mails und für die Rückmeldung | Assistent und Bericht nach dem Versand |
| Reverse-Proxy auf dem Server | TLS und echte Leser-IP |

## 1. Betriebsdateien auf den Server bringen

Das Abbild kommt fertig aus `ghcr.io/magicalwig34653/newsletter-rs` (linux/amd64 und linux/arm64). Auf den Server
kommen nur die Betriebsdateien aus dem Branch `deploy`:

```sh
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter
cd /srv/newsletter
```

## 2. Umgebungsdatei anlegen

```sh
cp .env.example .env && chmod 600 .env
openssl rand -hex 24                             # je einmal für die beiden Datenbank-Passwörter
openssl rand -base64 32                          # NEWSLETTER_ENCRYPTION_KEY (Mailserver-Passwörter)
C() { docker compose --env-file .env -f deploy/compose/compose.yaml "$@"; }
```

`.env` bleibt auf dem Server (steht in `.gitignore`). Einzutragen:

| Variable | Pflicht | Bedeutung |
|---|---|---|
| `NEWSLETTER_IMAGE_TAG` | ja | Fester Tag des Abbilds (`sha-<kurz>` oder `1.2.3`, nie `latest`) |
| `NEWSLETTER_PLATFORM` | ja | Plattform des Servers (`linux/amd64` oder `linux/arm64`) |
| `NEWSLETTER_PORT` | | Port auf `127.0.0.1` für den Proxy |
| `MAILPIT_UI_PORT`, `COMPOSE_PROJECT_NAME` | | nur bei Bedarf ändern: Port der Mailpit-Oberfläche, Name des Stacks (bestimmt auch den Netznamen) |
| `MARIADB_DATABASE`, `MARIADB_USER` | | Datenbank und Nutzer |
| `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD` | ja | nur Buchstaben und Ziffern |
| `NEWSLETTER_PUBLIC_URL` | ja | öffentliche Adresse mit `https://`; nur Anfragen von diesem Ursprung werden angenommen |
| `NEWSLETTER_ENCRYPTION_KEY` | ja | Schlüssel für die Mailserver-Passwörter in der Datenbank; neben die Sicherung legen (ohne ihn müssen die Passwörter neu eingegeben werden) |
| `NEWSLETTER_ACCENT_COLOR`, `NEWSLETTER_TOPIC`, `NEWSLETTER_CONSENT_VERSION` | | Farbe, Texte, Stand des Einwilligungstexts |
| `NEWSLETTER_TRUSTED_PROXIES` | | Nur Übernahme beim ersten Start; gepflegt in der Verwaltung unter „Server“ (Schritt 4) |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_FROM`, `NEWSLETTER_SENDER_NAME` | | Nur für den Probelauf: `mailpit`, `1025`, `none`, eine Absenderadresse unter `example.test` und ein Name. Beim ersten Start entsteht daraus einmalig der Mailserver „mailpit“ (Gruppe „Einmalige Übernahme“ in `.env.example`); danach gelten die Werte nicht mehr. Leer lassen = Mailserver gleich in der Verwaltung anlegen |
| `NEWSLETTER_REPORT_TO` | | Nur Übernahme beim ersten Start; gepflegt in der Verwaltung unter „Einstellungen“ („Bericht nach dem Versand an“) |
| `NEWSLETTER_MCP_TEST_ADDRESSES` | | Nur Übernahme beim ersten Start; gepflegt unter „Einstellungen“ („Test-Mails des Assistenten an“). Ohne Eintrag keine Test-Mail und damit keine Freigabe |
| `NEWSLETTER_MCP_IMPORT_DIR` | | Import-Ordner im Container; leer = Import über den Assistenten aus |
| `NEWSLETTER_FOTO_QUELLEN` | | Ursprung der Download-Links von Chat-Anhängen (z. B. `https://chat.example.test`); leer = Fotos aus dem Chat aus |
| `NEWSLETTER_MCP_HTTP` | | Nur Übernahme beim ersten Start; danach in der Verwaltung unter „Server“ („Assistenten-Zugang“, Schritt 6) |
| `NEWSLETTER_PASSKEY_RP_ID` / `NEWSLETTER_PASSKEY_ORIGIN` | | Nur nötig, wenn die Verwaltung nicht unter `NEWSLETTER_PUBLIC_URL` läuft. Passkeys brauchen `https://` und einen Namen (keine IP-Adresse) |

## 3. Starten und prüfen (Probelauf mit Mailpit)

```sh
C up -d
C ps                                             # app, db, mailpit: healthy
C logs app                                       # keine Fehler
curl -i http://127.0.0.1:<NEWSLETTER_PORT>/ready     # 200
```

Beim Start legt das Programm seine Tabellen selbst an und übernimmt einmalig den Mailserver aus `SMTP_*` (im
Protokoll: „Mailserver aus der Umgebung übernommen“). Die Oberfläche von Mailpit ist nur lokal erreichbar:
vom eigenen Rechner `ssh -L 8025:127.0.0.1:8025 <server>`, dann `http://127.0.0.1:8025`.

## 4. Reverse-Proxy

Der Proxy leitet die öffentliche Adresse auf `127.0.0.1:<NEWSLETTER_PORT>` weiter und setzt `X-Forwarded-For`
(Caddy von selbst; nginx: `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`). Kommt der Proxy aus einem
privaten Netz (Regelfall), ist nichts einzutragen. Sonst in der Verwaltung unter „Server“ bei „Zusätzliche Proxys“ die
Adresse eintragen, von der er ankommt, meist das Gateway (wirkt ohne Neustart):

```sh
docker network inspect newsletter_default --format '{{(index .IPAM.Config 0).Gateway}}'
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

1. In der Verwaltung unter „Server“ den Assistenten-Zugang einschalten (braucht `https://`; wirkt ohne Neustart, die
   Seite zeigt die Adresse `https://…/mcp`).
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
   Passkey bestätigen, oder sich mit E-Mail-Adresse und Passwort (samt Code) anmelden. Danach zeigt der
   Client die Werkzeuge (Entwurf, Test-Mail, Freigabe, Anhalten/Fortsetzen, Bericht, Liste, Import).

Eine Anmeldung gilt 30 Tage ab der letzten Nutzung (Zugriffs-Token 1 Stunde, wird automatisch erneuert).
Wer gesperrt wird oder das Recht verliert, kommt mit dem nächsten Aufruf nicht mehr hinein. Einzelne
Anmeldungen widerruft der Client über `/oauth/revoke`; ein wiederverwendetes Refresh-Token sperrt die
Anmeldung von selbst.

`newsletter mcp` (stdio) gibt es weiterhin, aber nur für lokale Tests; eine Anbindung per SSH ist nicht
vorgesehen.

### Verwaltung und Passkeys

Verwaltung (`<öffentliche Adresse>/verwaltung`) und Assistenten-Anmeldung gehen per Passkey oder per
E-Mail-Adresse und Passwort (siehe README, „Anmeldung: Passwort oder Passkey“). Passkeys brauchen `https://` und einen Namen; bei einer IP-Adresse oder `http://` (außer
`localhost`) meldet das Programm beim Start „Passkeys sind aus“, und niemand kann sich anmelden.

1. Ersten Verwalter anlegen. Das Programm gibt einen Link aus, gültig 60 Minuten und nur einmal:
   ```sh
   C exec -T app /usr/local/bin/newsletter benutzer anlegen --email <adresse> --name "<name>"
   ```
2. Den Link auf dem Gerät öffnen, mit dem die Person sich künftig anmeldet, Gerätename eintragen und
   „Passkey einrichten“ wählen. Danach ist sie angemeldet.
3. Unter „Konto“ gleich einen zweiten Passkey anlegen (z. B. Handy oder Sicherheitsschlüssel). Der letzte
   Passkey lässt sich nicht entfernen.
4. Weitere Personen legt man unter „Personen & Rechte“ an, mit Einladung per E-Mail oder mit einem Link zum
   Weitergeben; der Link gilt 48 Stunden. Hat jemand kein Gerät mehr mit Passkey, schickt ein Verwalter auf der
   Seite der Person mit „Zugang zurücksetzen“ einen neuen Link (48 Stunden),
   oder die Person fordert ihn auf der Anmeldeseite unter „Kein Passkey zur Hand?“ selbst an (60 Minuten).
5. Sperrt man sich ganz aus (kein Verwalter hat mehr einen Passkey), legt Schritt 1 mit derselben Adresse
   einen neuen Link an.

## 7. Auf den echten Postausgang umstellen

1. Probedaten verwerfen, solange noch keine echten Kontakte da sind. **Löscht die ganze Datenbank:**
   `C down -v`
2. Nur Programm und Datenbank starten (ohne Mailpit): `C up -d app db`. Die `SMTP_*`-Werte und
   `NEWSLETTER_SENDER_NAME` aus `.env` entfernen; sie gelten ohnehin nicht mehr.
3. In der Verwaltung unter „Mailserver“ den echten Postausgang anlegen (Server, Port, Verschlüsselung STARTTLS
   oder TLS mit Port 465, Benutzer, Passwort, Absendername und -adresse, Grenzen), als Standard markieren und
   „Test-Mail an mich“ schicken. Danach den Mailserver „mailpit“ löschen.
4. Mit der eigenen Adresse anmelden, bestätigen, abmelden. Prüfen: Mail kommt an, nicht im Spam, in den
   Kopfzeilen SPF und DKIM „pass“.
5. Eine Test-Mail über den Assistenten an die Prüfadresse. Erst danach importieren.

## 8. Kontakte aus Mailchimp importieren

Der Import verschickt keine Mails. Erst der Probelauf (speichert nichts), Zahlen vergleichen, dann ausführen.
Vorher eine Sicherung ziehen (Schritt 9, bei Swarm [Sicherung](#sicherung)). Der laufende Stand muss den
ZIP-Import enthalten: Abbild `sha-<kurz>` ab dem Merge dieser Funktion (Schritt 10, bei Swarm
[Update](#update)).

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

### Weg A: in der Verwaltung hochladen (empfohlen, auch bei Swarm)

Es kommt keine Datei auf den Server.

*Verwaltung → Import* → bei **ZIP-Datei aus Mailchimp** das ZIP wählen → Zeitzone `Europe/Berlin` →
**Probelauf** → Zahlen vergleichen → **Import ausführen**.

### Weg B: auf dem Server (nur Docker Compose)

Datei vom eigenen Rechner nach `/srv/newsletter-import/mailchimp.zip` kopieren. Der Ordner liegt bewusst neben
`/srv/newsletter`: dort ist der Branch `deploy` ausgecheckt und bleibt unverändert.

```sh
ssh <server> 'mkdir -p /srv/newsletter-import && chmod 755 /srv/newsletter-import'
scp ~/Downloads/<export>.zip <server>:/srv/newsletter-import/mailchimp.zip
ssh <server> 'chmod 644 /srv/newsletter-import/mailchimp.zip'   # der Nutzer im Container muss lesen können
```

Dann auf dem Server, in `/srv/newsletter` und mit `C` aus Schritt 2:

```sh
C run --rm --no-deps -v /srv/newsletter-import:/import:ro app import mailchimp \
  --zip /import/mailchimp.zip --zeitzone Europe/Berlin     # Probelauf; speichern: --ausfuehren anhängen
```

### Probelauf: diese Zahlen werden erwartet

Die Verwaltung zeigt nach dem Probelauf alles ohne Aufklappen; das Unterkommando (Weg B) nennt dieselben Zahlen
in den Zeilen seines Berichts.

| In der Verwaltung | Im Bericht des Unterkommandos | Erwartet |
|---|---|---|
| „Probelauf: Es wurde nichts gespeichert.“ | „Trockenlauf – nichts gespeichert“ | |
| *Je Status*, Spalte **In den Dateien**: Angemeldet / Abgemeldet / Bereinigt | Gelesene Zeilen | die in Mailchimp notierten Zahlen *Subscribed* / *Unsubscribed* / *Cleaned* |
| *Je Status*, Spalte **Neu** | Neu angelegt, darunter je Status | wie „In den Dateien“, abzüglich Doppelte, Übersprungene und Adressen, die schon in der Datenbank stehen (eigene Testadresse aus Schritt 7). Abgemeldete und Bereinigte stehen in ihren Zeilen, nicht bei den Angemeldeten |
| *Je Status*, Spalte **Geändert** | Geändert | 0, höchstens die eigenen Testadressen |
| Nicht übernommen | Nicht übernommen (Dateien im ZIP) | nur `nonsubscribed_…` (nie angemeldet) und SMS-Daten; fehlt der Abschnitt, ist auch gut |
| Übersprungene Zeilen | Übersprungene Zeilen | keine; sonst jede Zeile ansehen |
| Angemeldet ohne Bestätigungszeit | Angemeldet ohne Bestätigungszeit | Anmeldungen ohne Bestätigungszeit als Nachweis; bei vielen vor dem Ausführen klären |

Passt eine Zahl nicht, nicht ausführen. Bricht der Probelauf mit einer Meldung ab (fehlende Spalte,
unbekannte Datei im ZIP), ist nichts gespeichert; die Meldung nennt die Datei.

Nach dem echten Lauf noch einen Probelauf: Neu 0 und Geändert 0 (Weg B: denselben Befehl ohne `--ausfuehren`).
Danach das ZIP auf dem eigenen Rechner löschen, bei Weg B auch auf dem Server
(`rm /srv/newsletter-import/mailchimp.zip`).

**Zeitzone:** Die Zeitangaben im Export tragen keine Zeitzone, und Mailchimp dokumentiert sie nicht; nach
Berichten Dritter ist es die im Mailchimp-Konto eingestellte. Steht dort etwas anderes als Berlin, diese
angeben. Eine falsche Wahl verschiebt nur die gespeicherten Nachweiszeiten um die Stundendifferenz.

### Checkliste Mo 7.12.

- [ ] Server läuft mit einem Abbild, das den ZIP-Import enthält
- [ ] In Mailchimp Subscribed / Unsubscribed / Cleaned notiert
- [ ] Audience exportiert, ZIP heruntergeladen, nicht entpackt
- [ ] Sicherung gezogen
- [ ] Probelauf: Zahlen stimmen mit der Notiz überein, 0 übersprungene Zeilen
- [ ] Import ausgeführt, zweiter Probelauf zeigt 0 neu und 0 geändert
- [ ] ZIP auf dem Rechner (bei Weg B auch auf dem Server) gelöscht
- [ ] In Mailchimp bis zum Versand nichts mehr ändern, sonst neu exportieren und noch einmal importieren

## 9. Sicherung

```sh
deploy/compose/backup.sh          # nach backups/newsletter-<Zeit>/ (Dump, Zeilenzahlen, Prüfsummen), die letzten 14
```

`deploy/compose/update.sh` sichert vor jedem Update selbst. Für die Zeit dazwischen läuft nichts von selbst: ab dem
echten Import täglich einplanen (z. B. per cron). Die Sicherung enthält personenbezogene Daten: verschlüsselt und
außerhalb des Servers aufbewahren. Der Schlüssel `NEWSLETTER_ENCRYPTION_KEY` steht nicht darin.

## 10. Späteres Update

Erst sichern (Schritt 9), dann:

```sh
scripts/pull-deploy.sh                           # Betriebsdateien aus deploy
# NEWSLETTER_IMAGE_TAG in .env auf den neuen Tag setzen (sha-<kurz> aus GHCR)
C up -d app
```

Kürzer geht es mit `deploy/compose/update.sh` (sichert vorher, fragt einmal).

**Einmalig beim Update auf die Mailserver-Verwaltung** (Installationen von vorher): `deploy/compose/update.sh` legt den
Schlüssel für die Mailserver-Passwörter selbst in `.env` an. Von Hand vor `C up` (ohne ihn bricht Compose ab, bevor
etwas geändert wird):

```sh
echo "NEWSLETTER_ENCRYPTION_KEY=$(openssl rand -base64 32)" >> .env
```

Der Schlüssel gehört zur Sicherung und wird nie geändert. Der erste Start übernimmt `SMTP_*` samt `SMTP_PASS`,
Absender und Grenzen als Standard-Mailserver; danach in der Verwaltung unter „Mailserver“ „Test-Mail an mich“
schicken. Die `SMTP_*`-Werte bleiben bis nach dem ersten Versand in `.env` (Rückweg).

## Schlüssel wechseln

Mit `NEWSLETTER_ENCRYPTION_KEY` liegen die Mailserver-Passwörter, Website-Schlüssel und Turnstile-Geheimnisse
verschlüsselt in der Datenbank. Gewechselt wird, indem das Programm einmal beide Schlüssel bekommt: Beim Start
verschlüsselt es alles mit dem neuen neu und meldet die Zahl im Log. Vorher die Datenbank sichern.

```sh
deploy/swarm/settings.sh --rotate NEWSLETTER_ENCRYPTION_KEY    # Compose: deploy/compose/settings.sh
deploy/swarm/update.sh --redeploy                              # Compose: deploy/compose/update.sh
```

Der bisherige Schlüssel bleibt bis zum Ausrollen eingetragen; die App verschlüsselt beim Start alles neu und meldet die
Zahl im Log, danach leert `update.sh` den Eintrag. Den neuen Schlüssel aus `schluessel-sichern.txt` wegsichern. Ist ein
Geheimnis weder mit dem alten noch mit dem neuen Schlüssel lesbar, bricht der Start ab und ändert nichts.


## Rückweg

### Rückweg bei mehreren Kunden

Ein Abbild von vor Mandanten Stufe 2 trennt keine Kunden: ein Newsletter ginge dort an die Empfänger aller Kunden.
`update.sh --rollback` (Compose und Swarm) prüft das und bricht auf ein solches Abbild mit Begründung ab, sobald die
Datenbank mehr als einen Kunden hat, oder wenn sich die Zahl nicht feststellen lässt. Geändert ist dann nichts.

- Die Prüfung sieht am Programm im Zielabbild nach, ob es Kunden trennt; Rückwege zwischen Abbildern mit
  Kundentrennung laufen wie bisher.
- Die Kundenzahl kommt aus `newsletter migrate` mit dem laufenden Abbild (im Swarm der Job `<STACK>_migrate`). Dabei
  wird die Datenbank auf dessen Schema gebracht, was im Normalfall schon so ist.
- Stattdessen: mit `update.sh --tag` auf ein korrigiertes Abbild gehen oder mit `--rollback --tag` auf ein früheres,
  das Kunden schon trennt. Als Letztes die Sicherung von vor dem zweiten Kunden zurückspielen (alles seither ist weg).
- Die Sperre wirkt nur über `update.sh`. Den Tag deshalb nicht von Hand in `.env` zurücksetzen.

Benutzer, die ein altes Abbild nach einem Rückweg anlegt, bekommen beim erneuten Update die Mitgliedschaft beim
ersten (dann einzigen) Kunden.

**Erste Einrichtung geht schief:** `C stop` (Daten bleiben erhalten) und im Proxy den Eintrag entfernen. Das
bisherige Verfahren läuft unverändert weiter.

**Assistenten-Zugang abschalten:** in der Verwaltung unter „Server“ ausschalten (`NEWSLETTER_MCP_HTTP` in `.env`
wirkt nach dem ersten Start nicht mehr). `/mcp`, `/oauth/…` und die Metadaten antworten danach mit 404, bestehende Anmeldungen gelten
nicht mehr. Die OAuth-Tabellen bleiben stehen und stören ältere Abbilder nicht (Datenbankänderungen siehe unten).

**Laufender Versand mit Fehler:** im Chat „anhalten“, oder
`C exec -T app /usr/local/bin/newsletter campaign pause <Nummer>`. Schon verschickte Mails bleiben verschickt.

**Update geht schief, zurück auf das vorige Abbild (Compose, Daten bleiben):** `deploy/compose/update.sh --rollback`.
Das Skript setzt den alten Tag und `NEWSLETTER_MIGRATE_ON_START=aus` in `.env` (sonst startet das ältere Abbild nicht
gegen die neuere Datenbank), das nächste Update schaltet die Migrationen wieder ein. Bei mehreren Kunden siehe
[Rückweg bei mehreren Kunden](#rückweg-bei-mehreren-kunden). Was dabei sonst gilt, steht unter
[Rückweg hinter die Mailserver-Verwaltung](#rückweg-hinter-die-mailserver-verwaltung).

**Daten kaputt:** Sicherung zurückspielen (entsteht vor jedem Update, Schritt 9):

```sh
deploy/compose/restore.sh backups/newsletter-<Zeit>   # fragt nach, hält die App an, ersetzt die Datenbank
# NEWSLETTER_IMAGE_TAG in .env auf den vorherigen Tag setzen, dann:
C up -d app
```

Anmeldungen und Abmeldungen seit der Sicherung gehen dabei verloren; Abmeldungen aus diesem Zeitraum
vor dem nächsten Versand von Hand nachtragen.

## Swarm

Regelweg wie bei Todolino und Timetrack (Regelwerk für Server-Projekte). Das Programm ist zustandslos: Daten nur in
der externen MariaDB, Geheimnisse als Swarm-Secrets, Migrationen als Einmal-Job vor dem Ausrollen. Werte und
Secrets im Überblick: [BETRIEB.md](BETRIEB.md).

### Vorher

- Swarm-Manager mit Zugriff auf `ghcr.io` (`docker login ghcr.io`, solange das Paket privat ist).
- **Kein vorhandenes Docker-Netz nötig.** Wie Todolino (Port 38080): Der Stack bringt sein eigenes Netz `intern` mit
  und veröffentlicht die App über das Routing Mesh auf dem Host-Port `NEWSLETTER_SWARM_PORT` (Standard `38090`,
  `setup.sh --port`). Der TLS-Proxy des Servers (TLS 1.3) leitet die öffentliche Adresse auf
  `http://127.0.0.1:38090` und setzt `X-Forwarded-For` (nginx: `proxy_set_header X-Forwarded-For $remote_addr;`).
- **Leser-IP:** Über das Routing Mesh kommt der Proxy aus dem Netz `ingress` beim Programm an (meist `10.0.0.0/24`,
  `docker network inspect ingress --format '{{(index .IPAM.Config 0).Subnet}}'`). Als privates Netz gilt es automatisch;
  nur ein öffentliches Netz trägt man in der Verwaltung unter „Server“ bei „Zusätzliche Proxys“ ein.
- **Port von außen sperren:** Swarm veröffentlicht auf allen Schnittstellen, und Docker umgeht `ufw`. Sonst kann
  jemand den Port direkt aufrufen und eine fremde Leser-IP vortäuschen. Regel in der Kette `DOCKER-USER`, z. B.
  `sudo deploy/swarm/firewall.sh block` (IPv4 und IPv6, mit systemd auch nach einem Neustart; `check`, `remove`;
  `setup.sh` fragt danach, ohne Terminal `--firewall`). Mit mehreren Nodes auf jedem ausführen.
- Externe MariaDB. Datenbank und Benutzer legt `setup.sh` auf Wunsch selbst an (Verwalter-Zugang einmal eingeben, er
  wird nicht gespeichert). Von Hand:
  `CREATE DATABASE newsletter; CREATE USER 'newsletter'@'%' IDENTIFIED BY '<passwort>'; GRANT ALL ON newsletter.* TO 'newsletter'@'%';`
- Die Punkte aus „Vorher klären“ oben (Adresse, Postausgang, Absender, Prüfadressen).

### Erstinstallation

```sh
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter
cd /srv/newsletter
deploy/swarm/setup.sh --dry-run   # zeigt, welche Angaben, Secrets und Dienste eingerichtet würden
deploy/swarm/setup.sh             # legt .env (0600) und die Secrets an, dann update.sh
```

`setup.sh` fragt drei Dinge: öffentliche Adresse, Datenbank (Host, Port, Name, Benutzer, Name des Secrets, Passwort)
und die erste Person mit Zugang; Passwörter verdeckt. Alles andere bekommt einen Standard (Host-Port 38090, ohne
Sicherungsbefehl), änderbar in der Übersicht, mit Optionen oder später mit `settings.sh`. Vor dem Anlegen prüft es die Anmeldung an der Datenbank
(`select 1` in einem Wegwerf-Container `mariadb:12.3`). Scheitert sie, können Sie im Dialog die Angaben korrigieren
oder Datenbank und Benutzer anlegen lassen. Dabei geben Sie einmal den Verwalter-Zugang ein. Das Skript erzeugt
das Passwort für den Newsletter-Benutzer und prüft die Anmeldung damit. Mit `--yes` bricht das Skript bei einem
Anmeldefehler ab. `--skip-checks` überspringt die Prüfung. Ein vorhandenes Datenbank-Secret bleibt
unverändert. Daraus entstehen die
`.env` im Projektordner (auch `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`) und die Secrets `newsletter_db_password`
(nur das Passwort; die Verbindung ist ohne TLS), `newsletter_encryption_key` (Schlüssel der Mailserver-Passwörter, neu erzeugt oder aus
`--encryption-key-file`; nie löschen) sowie `newsletter_website_key` und `newsletter_turnstile_secret`
(Website-Anbindung über die PHP-Bibliothek: Schlüssel aus `--website-key-file`, z. B. `openssl rand -hex 32`, und
der geheime Turnstile-Schlüssel der Website aus `--turnstile-secret-file`; ohne beide eine leere Zeile, die
Anbindung ist dann aus). Passwörter stehen nie in der `.env`. Danach zeigt es den
Trockenlauf von `update.sh` und rollt nach Rückfrage aus. Eine vorhandene `.env` oder vorhandene Secrets
überschreibt es nie; bricht ein Lauf nach dem Anlegen der Secrets ab, geht es mit `--keep-secrets` weiter.

Lehnt Docker beim Ausrollen eine Änderung mit „update out of sequence“ ab (Swarm schreibt gerade selbst am Dienst),
wiederholt `update.sh` den Schritt selbst. Bleibt es dabei, nennt es den nächsten Befehl (`update.sh --redeploy`).

Ohne Rückfrage (alle Angaben als Optionen, Passwörter aus Dateien mit Modus 600; `--help` listet alle):

```sh
deploy/swarm/setup.sh --yes --tag sha-<kurz> \
  --public-url https://newsletter.example.test --port 38090 \
  --db-host db.example.test --db-password-file /root/newsletter-db-pw \
  --website-key-file /root/newsletter-website-key --turnstile-secret-file /root/newsletter-turnstile \
  --admin-email verwaltung@example.test --admin-name "Verwaltung"
```

`--tag` legt bei Bedarf den Stand fest. Ohne die Option gilt der Release-Kanal aus `.env`.
`--admin-email` und `--admin-name` legen nach dem Ausrollen den ersten Zugang an. Im Dialog können Sie das auf später
verschieben und erst den Proxy einrichten. Der Einrichtungslink gilt 60 Minuten. Danach richtet die erste Person in
der Verwaltung unter „Mailserver“ den Postausgang mit Absender ein und schickt „Test-Mail an mich“.

Für den Probelauf ohne echten Versand in der Verwaltung zuerst einen Mailserver auf einen Mailpit anlegen (Server
des Mailpits, Port 1025, Verschlüsselung „Keine“, ohne Benutzer) und erst nach Schritt 5 („Durchklicken“) den
echten Postausgang als weiteren Mailserver anlegen, zum Standard machen und den Mailpit löschen (Schritt 7).

**Bestehende Installation (vor den Mailservern):** Keine Handarbeit. Das nächste `update.sh` legt den fehlenden
Schlüssel `newsletter_encryption_key` an (scheitert das, bricht es vor jeder Änderung ab) und bindet das alte Secret
`newsletter_smtp_pass` über `stack.smtp-pass.yaml` weiter ein. Der erste Start übernimmt `SMTP_*` samt Passwort,
Absender und Grenzen aus `.env` einmalig als Standard-Mailserver. Danach in der Verwaltung unter „Mailserver“
„Test-Mail an mich“ schicken.

Aufräumen erst **nach dem ersten erfolgreichen Versand** (bis dahin braucht der Rückweg Secret und `SMTP_*`):

```sh
docker service update --secret-rm newsletter_smtp_pass --env-rm SMTP_PASS_FILE newsletter_app
docker secret rm newsletter_smtp_pass
# danach SMTP_* aus .env nehmen (settings.sh --unset SMTP_HOST --unset SMTP_FROM …)
```

Der Tag ist immer fest: `sha-<kurz>` (jeder Stand von `main`) oder ein Release `1.2.3`. Ohne `--tag` nimmt
`update.sh` den Build hinter `latest` und schreibt dessen `sha-<kurz>` in `.env`.

### Smoke nach dem Ausrollen

```sh
docker service ls --filter name=newsletter_         # newsletter_app 1/1, newsletter_migrate 0/0
docker service logs --tail 50 newsletter_app        # keine Fehler
curl -fsS https://<öffentliche Adresse>/ready      # {"status":"ok"}
```

Danach Schritt 5 („Durchklicken“) mit einer erfundenen Adresse. Vor dem Ausrollen prüft
`scripts/swarm-smoke.sh` (`make smoke-swarm`) denselben Ablauf auf einem Wegwerf-Swarm: `setup.sh --dry-run`,
Erstinstallation mit `setup.sh --yes` samt erstem Verwalter, Anmeldung bis zur Mail in Mailpit, `settings.sh --set`
mit `update.sh --redeploy`, Update, Rückweg. Die CI fährt ihn bei jedem Push.

### Einstellungen ändern

```sh
cd /srv/newsletter
deploy/swarm/settings.sh                            # Menü (whiptail): Gruppen, Prüfen, Speichern, Anwenden
deploy/swarm/settings.sh --set NEWSLETTER_SWARM_PORT=38091                  # ohne Menü
deploy/swarm/settings.sh --check                    # gesamte .env prüfen
deploy/swarm/update.sh --redeploy --dry-run         # zeigt, was ausgerollt würde
deploy/swarm/update.sh --redeploy                   # gleicher Stand, neue Werte, rollierend
```

`settings.sh` prüft Typ und Grenzen (Tabelle `deploy/swarm/config-registry.tsv`, Erklärungen mit `--info KEY`),
lehnt unbekannte Variablen und Geheimnisse ab, setzt Werte mit Leerzeichen in Anführungszeichen und speichert atomar
mit Modus 0600; vorher entsteht `.env.bak.JJJJMMTT-HHMMSS`. `--set` rollt nie aus; im Menü rollt „Anwenden“ erst
nach Bestätigung aus (`update.sh --redeploy`). Angeboten wird nur, was nach dem ersten Start wirkt; alles andere
steht in der Verwaltung. Secrets ändern: [BETRIEB.md](BETRIEB.md#secrets-nie-in-env).

### Bestehenden Ordner verkleinern

Ordner, die ohne `--depth 1 --single-branch` geklont wurden, holen mit jedem `git pull` alle Branches samt Bildern
und PDFs (mehrere hundert MB). Gebraucht wird weniger als 1 MB. Einmalig auf dem Server; App, `.env`, `backups/` und
Secrets bleiben unberührt, es wird nichts neu gestartet.

Den Block am Stück in die Shell einfügen. Er läuft in Klammern: Schlägt ein Schritt fehl (z. B. eigene Commits auf
dem Server), hört er dort auf, ohne die SSH-Sitzung zu beenden.

```sh
(
set -e
cd /srv/newsletter                      # der Ordner, in dem .env liegt
du -sh .git; du -sh backups 2>/dev/null || true      # vorher
git config --replace-all remote.origin.fetch +refs/heads/deploy:refs/remotes/origin/deploy
# Kurz die ganze Geschichte nur von deploy holen (klein), damit die Prüfung auf eigene Commits stimmt
git fetch -q --depth 2147483647 --no-tags origin +refs/heads/deploy:refs/remotes/origin/deploy
git merge-base --is-ancestor deploy refs/remotes/origin/deploy ||
  { echo "Abbruch: deploy hat eigene Commits, erst als Pull Request zurückgeben"; exit 1; }
git checkout -q deploy
# Lokale Zweige, die GitHub schon hat (z. B. main), halten sonst die ganze Geschichte fest
git for-each-ref --format='%(refname:short)' refs/heads | while read -r b; do
  [ "$b" = deploy ] || [ -z "$(git for-each-ref --contains "refs/heads/$b" refs/remotes refs/tags)" ] || git branch -qD "$b"
done
git for-each-ref --format='delete %(refname)' refs/remotes refs/tags | git update-ref --no-deref --stdin
git fetch -q --depth 1 --no-tags origin +refs/heads/deploy:refs/remotes/origin/deploy
git reset -q --keep refs/remotes/origin/deploy
git reflog expire --expire=now HEAD refs/heads/deploy
git gc -q --prune=now
du -sh .git; du -sh backups 2>/dev/null || true      # nachher
git for-each-ref --format='bleibt: %(refname)' refs/heads refs/stash
)
```

Der Block geht auch dann durch, wenn schon einzelne Aufräumbefehle gelaufen sind. Entfernt wird nur, was GitHub
ohnehin hat: andere Branches und die Versions-Tags (sie halten den größten Teil fest; `update.sh` holt sie bei Bedarf
neu). Eigene Commits in anderen Branches und `git stash` bleiben. Steht am Ende bei `bleibt:` mehr als
`refs/heads/deploy` und ist `.git` noch groß: Was du nicht brauchst, mit `git branch -D <Name>` bzw. `git stash drop`
entfernen und den Block noch einmal ausführen. Danach wie gewohnt: `deploy/swarm/update.sh`.

`backups/` wächst getrennt davon: Es bleiben die letzten 14 eingebauten Sicherungen. Weniger:
`deploy/swarm/settings.sh --set NEWSLETTER_BACKUP_KEEP=7` (wirkt bei der nächsten Sicherung).

### Update

```sh
cd /srv/newsletter && scripts/pull-deploy.sh        # Betriebsdateien aus deploy
deploy/swarm/update.sh --dry-run                    # Änderungsliste, Schritte
deploy/swarm/update.sh                              # Backup -> Migration -> rollierend (start-first) -> /ready
```

Scheitert der Healthcheck des neuen Stands, rollt Swarm von selbst zurück (`failure_action: rollback`) und
`update.sh` bricht mit Fehler ab.

`NEWSLETTER_IMAGE_TAG` in `.env` wechselt erst, wenn der neue Stand ausgerollt ist. Nach einem Abbruch (Abbild,
Migration, Ausrollen) steht dort weiter der alte: Ursache beheben und denselben Befehl erneut ausführen. Unter Compose
gilt das ebenso; startet dort der neue Container und wird nicht bereit, steht er als aktueller Stand in `.env`, und
`update.sh --rollback` führt zurück.

### Rückweg

- **Update zurücknehmen:** `deploy/swarm/update.sh --rollback` setzt auf `NEWSLETTER_IMAGE_TAG_PREVIOUS` zurück,
  ohne Migration. Das geht, weil Migrationen expand/contract sind und `/ready` neuere Migrationen duldet.
- **Auf einen bestimmten Stand:** `deploy/swarm/update.sh --rollback --tag sha-<kurz>` (vor der Mailserver-Verwaltung:
  `sha-df20f23`). Bei mehr als einem Kunden bricht ein Rückweg vor die Kundentrennung ab
  ([Rückweg bei mehreren Kunden](#rückweg-bei-mehreren-kunden)).
- **Daten kaputt:** `scripts/restore-db.sh backups/newsletter-<Zeit>` (siehe [Sicherung](#sicherung)), danach bei
  Bedarf `update.sh --rollback --tag <Stand der Sicherung>`.
- **Hinter die Mailserver-Verwaltung zurück:** derselbe Befehl, siehe nächster Abschnitt.
- **Swarm-Weg ganz zurücknehmen:** `docker stack rm newsletter` (die Datenbank bleibt), im Proxy den Eintrag
  entfernen; das bisherige Verfahren läuft unverändert weiter.

### Rückweg hinter die Mailserver-Verwaltung

Gilt für Swarm (`update.sh --rollback`) und Compose (siehe „Rückweg“ oben). Die migrierte Datenbank bleibt, wie sie
ist; Empfänger, Versände und Anmeldungen bleiben erhalten. Auf dem alten Abbild:

- läuft der Server: öffentliche Seiten, Verwaltung, Assistent über `/mcp`, laufende Versände;
- laufen die Befehle `newsletter campaign`, `benutzer`, `import` und `mcp` **nicht** („migration 14 was previously
  applied but is missing“). Versenden und importieren dann über die Verwaltung oder den Assistenten;
- gelten wieder die Werte aus `.env` (`SMTP_*`, Absender, `NEWSLETTER_SEND_PER_*`) und im Swarm das Secret
  `newsletter_smtp_pass`. Was inzwischen unter „Mailserver“ geändert wurde, sieht das alte Abbild nicht; darum beides
  bis nach dem ersten Versand stehen lassen. Die heutigen Sendungen zählen für die Grenzen mit.

Das erneute Update nimmt die Mailserver unverändert wieder auf; Entwürfe aus der Zwischenzeit gehen über den Standard.
Durchgespielt mit `make update-probe` (Protokoll: `docs/abnahme/update-probe.md`).

### Sicherung

`update.sh` sichert vor jedem Update selbst, mit `scripts/backup-db.sh`: ein Einmal-Dienst auf diesem Manager liest die
externe MariaDB mit dem Secret `<STACK>_db_password` und legt Dump, Zeilenzahlen und Prüfsummen unter
`backups/newsletter-<Zeit>/` ab (Modus 0700, die letzten 14; `backups/` ist in Git ignoriert). Scheitert die Sicherung,
wird nichts geändert.

```sh
scripts/backup-db.sh                                        # jetzt sichern
sudo scripts/daily-backup.sh                                # jede Nacht sichern (Compose: --compose)
scripts/restore-db.sh backups/newsletter-<Zeit>             # ersetzt die Datenbank; hält die App an, startet sie wieder
scripts/restore-db.sh backups/newsletter-<Zeit> restore_probe   # Probe in eine neue Datenbank, die App läuft weiter
```

- Tägliche Sicherung: `setup.sh` fragt danach (ohne Dialog: `--daily-backup`), nachträglich `sudo
  scripts/daily-backup.sh`. Das schreibt `/etc/cron.d/newsletter-daily-backup` (03:15 Uhr, als Besitzer der `.env`,
  gleicher Weg wie vor einem Update, also auch `NEWSLETTER_BACKUP_COMMAND`); Meldungen in
  `backups/daily-backup.log`. Abschalten: die Datei löschen. `healthcheck.sh --setup` zeigt, ob sie eingerichtet ist.
  Nach einem Umzug des Projektordners die Datei löschen und neu einrichten.
- Für `restore_probe` braucht der Datenbank-Benutzer das Recht `CREATE` darauf
  (`GRANT ALL PRIVILEGES ON \`restore\\_%\`.* TO newsletter@'%';`); zum Ersetzen der eigenen Datenbank genügen seine
  Rechte.
- Eigener Weg statt der eingebauten Sicherung: `NEWSLETTER_BACKUP_COMMAND` in `.env` (Exitcode 0 = gelungen), in
  einfachen Anführungszeichen, denn `update.sh` liest `.env` als Shell-Datei; `settings.sh --set` und
  `setup.sh --backup-command` schreiben das so.
- Die Dumps enthalten Personendaten: verschlüsselt auch außerhalb des Servers aufbewahren. Wiederherstellung einmal je
  Quartal proben und in `docs/BETRIEB.md` eintragen.

### Änderungen auf dem Server

Nie im Checkout ändern: `update.sh` verweigert das Update bei lokalen Änderungen. Stattdessen auf einen Branch
`server/<host>-<datum>` committen, pushen und als Pull Request gegen `main` öffnen; nach dem Merge kommt die
Änderung über den Branch `deploy` zurück.

### Replikas und bevorzugter Node

```sh
docker node ls                                                            # Namen der Nodes (settings.sh bietet sie zur Auswahl an)
deploy/swarm/settings.sh --set NEWSLETTER_BEVORZUGTER_NODE=node-1 --set NEWSLETTER_REPLICAS=2
deploy/swarm/update.sh --redeploy
docker service ps newsletter_app-bevorzugt newsletter_app                 # wo die Replikas laufen
deploy/swarm/healthcheck.sh                                               # beide Dienste, Hinweis, wenn der Ersatz arbeitet
```

- Mit einem bevorzugten Node gibt es zwei Dienste: `newsletter_app-bevorzugt` läuft nur auf diesem Node und hat einen
  eigenen Port (`NEWSLETTER_BEVORZUGT_PORT`, Standard 38091, Replikas `NEWSLETTER_BEVORZUGT_REPLICAS`);
  `newsletter_app` läuft auf den übrigen Nodes als Ersatz auf dem allgemeinen Port (`NEWSLETTER_SWARM_PORT`, Standard
  38090, Replikas `NEWSLETTER_REPLICAS`). Der Swarm braucht dafür mindestens zwei Nodes.
- **TLS-Proxy anpassen** (nginx-Beispiel `deploy/proxy/nginx.conf.example`): bevorzugter Port zuerst, allgemeiner Port nur
  als Ersatz (`backup`), dazu das Ratelimit für die Anmeldung. Fällt der Node aus, nimmt nginx den Ersatz ohne Eingriff;
  kehrt er zurück, ruft nginx wieder den bevorzugten Port. Beide Ports von außen sperren.
- Beim Wechsel auf den Ersatz beginnen die Zähler der Anmeldesperre (und die anderen je Replika geführten Zähler) neu;
  das Ratelimit am Proxy gilt weiter.
- Es gibt keinen Wächter und keinen Docker-Socket im Stack. Reste der ersten Fassung (Dienst `newsletter_node-waechter`,
  Kennzeichen `newsletter.bevorzugt` am Node) räumt `update.sh` einmal von selbst ab.
- Die Datenbank muss von allen Nodes erreichbar sein. `admin.sh anlegen` geht von jedem Manager aus, auch wenn die App
  auf einem anderen Node läuft.
- Zurück zu freier Verteilung: `settings.sh --unset NEWSLETTER_BEVORZUGTER_NODE`, dann `update.sh --redeploy`. Das Skript
  rollt zuerst den allgemeinen Dienst ohne Einschränkung aus und entfernt danach `app-bevorzugt`; den Port 38091 dann aus
  dem Proxy nehmen.


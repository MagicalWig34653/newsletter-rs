# Deploy-Anleitung

Für die erste Einrichtung auf dem Server. Erst läuft alles gegen den Testmailserver Mailpit (es geht keine
Mail raus), danach wird auf den echten Postausgang umgestellt. Hintergründe stehen in der
[README](../README.md#betrieb), offene Entscheidungen im
[Konzept, Abschnitt 6](konzept/technisches-konzept.md).

Es gibt zwei Wege, beide lesen dieselbe Umgebungsdatei `.env` im Projektordner (Rechte `600`):

- **Swarm** (Regelweg wie Todolino und Timetrack): Stack `deploy/swarm/stack.yaml`, Updates nur über
  `deploy/swarm/update.sh`, Geheimnisse als Swarm-Secrets, externe MariaDB. Siehe [Abschnitt Swarm](#swarm).
- **Docker Compose auf einem Host** ohne Swarm, mit eigener MariaDB und Mailpit: Schritte 1 bis 10 unten.

Die Schritte 5 bis 8 (Durchklicken, Assistent, echter Postausgang, Import) gelten für beide Wege; im Swarm statt
`C exec -T app …` den Befehl in der laufenden Replik ausführen (`docker exec $(docker ps -q -f name=newsletter_app) …`).

Für Compose: Läuft der vorhandene Reverse-Proxy selbst als Container, erreicht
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

## Checkliste Mo 7.12.

Die eine Checkliste für die Einrichtung am Montag; sie verweist auf die Schritte dieser Anleitung. Bis „Postausgang
umstellen“ geht keine Mail hinaus (Mailpit). **Weg: Swarm** (Regelweg, Abschnitt [Swarm](#swarm)); die Compose-Schritte 1
bis 4 gelten nur, wenn der Swarm nicht benutzt wird. Das Abbild kommt immer fertig aus GHCR (`sha-<kurz>`), nie vom
Mac und nie auf dem Server gebaut. Der Ablauf dieser Schritte ist auf dem Stand von `main` einmal komplett
durchgespielt: [Gesamtprobe](gesamtprobe-stufe1.md) (Compose, Mailpit, mit Bildern; der Swarm-Stack selbst wird von
`make smoke-swarm` und der CI geprüft).

**Vorher bereithalten**

- [ ] Öffentliche Adresse mit DNS-Eintrag und TLS (`https://` mit Namen: Passkeys gehen nicht mit IP oder `http://`)
- [ ] Postausgang (Host, Port, Zugang, TLS-Art, Mengengrenzen), SPF und DKIM der Absenderdomain; Absenderadresse und -name
- [ ] Prüfadresse für Test-Mails, Adresse für die Rückmeldung nach dem Versand
- [ ] Gerät mit Passkey für den ersten Verwalter und ein zweites als Reserve
- [ ] In Mailchimp *Subscribed* / *Unsubscribed* / *Cleaned* notiert, Audience exportiert, ZIP heruntergeladen und **nicht entpackt**

**Einrichten**

- [ ] Swarm: Abschnitt [Vorher](#vorher) und [Erstinstallation](#erstinstallation): `deploy/swarm/setup.sh --dry-run
      --tag sha-<kurz>`, dann ohne `--dry-run` (legt `.env` und Secrets an, rollt aus, mit `--admin-email` auch den
      ersten Verwalter); `newsletter_app 1/1`, `/ready` antwortet ([Smoke](#smoke-nach-dem-ausrollen)). Compose
      stattdessen: Schritte 1 bis 4.
- [ ] Website-Anbindung (PHP-Bibliothek `sdk/php`): Schlüssel (`openssl rand -hex 32`) und geheimer Turnstile-Schlüssel
      der Website liegen bereit und sind bei `setup.sh` angegeben (`--website-key-file`, `--turnstile-secret-file`);
      ohne beide bleibt die Anbindung aus, die Seiten des Programms funktionieren trotzdem
- [ ] **Swarm: Proxy** ([Vorher](#vorher)): TLS-Proxy des Servers leitet auf `http://127.0.0.1:38090` und setzt
      `X-Forwarded-For`; Netz `ingress` (`docker network inspect ingress …`, meist `10.0.0.0/24`) steht in
      `NEWSLETTER_TRUSTED_PROXIES` (`setup.sh --trusted-proxies`)
- [ ] **Swarm: Port 38090 von außen gesperrt** (Docker umgeht `ufw`; Regel in `DOCKER-USER`, siehe [Vorher](#vorher)).
      Prüfen: von einem fremden Rechner antwortet `http://<Server-IP>:38090` nicht, nur die öffentliche Adresse mit TLS.
      Sonst kann jemand den Port direkt aufrufen und eine fremde Leser-IP vortäuschen
- [ ] Nur bei Compose statt Swarm: Reverse-Proxy auf `127.0.0.1:<NEWSLETTER_PORT>`, `NEWSLETTER_TRUSTED_PROXIES`
      eingetragen (Schritt 4)
- [ ] [Durchklicken](#5-durchklicken) (Schritt 5) mit einer erfundenen Adresse: Bestätigungs-Mail in Mailpit, Link zeigt auf die öffentliche
      Adresse, **Leser-IP in der Datenbank ist die eigene öffentliche IP, nicht die des Proxys**, Abmelden
- [ ] Schritt 6, ersten Verwalter anlegen, Link binnen 60 Minuten öffnen, Passkey einrichten, unter „Konto“ einen zweiten
- [ ] Schritt 6, Assistent anbinden; im Chat Entwurf und Test-Mail, noch **nicht** freigeben
- [ ] Schritt 7, auf den echten Postausgang umstellen; Mail kommt an, nicht im Spam, SPF und DKIM „pass“; Test-Mail an
      die Prüfadresse

**Import** (Schritt 8, Weg A in der Verwaltung)

- [ ] Server läuft mit einem Abbild, das den ZIP-Import enthält
- [ ] Sicherung gezogen (Schritt 9 bzw. [Sicherung](#sicherung) bei Swarm)
- [ ] Probelauf: Zahlen stimmen mit der Notiz aus Mailchimp überein, 0 übersprungene Zeilen
- [ ] Import ausgeführt, zweiter Probelauf zeigt 0 neu und 0 geändert
- [ ] ZIP auf dem Rechner (bei Weg B auch auf dem Server) gelöscht
- [ ] In Mailchimp bis zum Versand nichts mehr ändern, sonst neu exportieren und noch einmal importieren

**Vor dem ersten echten Versand**

- [ ] Test-Mail gelesen (auch am Handy); Fotos nur als `https://`-Link (Stufe 1)
- [ ] Mengengrenzen zum Postausgang passend (Voreinstellung 10 je Minute: 500 Mails brauchen rund 50 Minuten)
- [ ] Freigabe nur mit dem Code aus der letzten Test-Mail; „Anhalten“ ist im Chat und in der Verwaltung möglich
- [ ] Sicherung täglich eingeplant (Schritt 9 bzw. Swarm)
- [ ] Nach dem Versand: Rückmeldung per Mail und Bericht prüfen, Abmeldungen und nicht erreichbare Adressen ansehen

Rückweg: Abschnitt [Rückweg](#rückweg) (Compose) bzw. [Swarm, Rückweg](#rückweg-1).

## 1. Betriebsdateien auf den Server bringen

Das Abbild kommt fertig aus `ghcr.io/magicalwig34653/newsletter-rs` (linux/amd64 und linux/arm64). Auf den Server
kommen nur die Betriebsdateien aus dem Branch `deploy`:

```sh
git clone --branch deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter
cd /srv/newsletter
```

## 2. Umgebungsdatei anlegen

```sh
cp .env.example .env && chmod 600 .env
openssl rand -hex 24                             # je einmal für die beiden Datenbank-Passwörter
C() { docker compose --env-file .env -f deploy/compose/compose.yaml "$@"; }
```

`.env` bleibt auf dem Server (steht in `.gitignore`). Einzutragen:

| Variable | Pflicht | Bedeutung |
|---|---|---|
| `NEWSLETTER_IMAGE`, `NEWSLETTER_IMAGE_TAG` | ja | Abbild und fester Tag (`sha-<kurz>` oder `1.2.3`, nie `latest`) |
| `NEWSLETTER_PLATFORM` | ja | Plattform des Servers (`linux/amd64` oder `linux/arm64`) |
| `NEWSLETTER_PORT` | | Port auf `127.0.0.1` für den Proxy |
| `MAILPIT_UI_PORT`, `COMPOSE_PROJECT_NAME` | | nur bei Bedarf ändern: Port der Mailpit-Oberfläche, Name des Stacks (bestimmt auch den Netznamen) |
| `MARIADB_DATABASE`, `MARIADB_USER` | | Datenbank und Nutzer |
| `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD` | ja | nur Buchstaben und Ziffern |
| `NEWSLETTER_PUBLIC_URL` | ja | öffentliche Adresse mit `https://`; nur Anfragen von diesem Ursprung werden angenommen |
| `NEWSLETTER_SENDER_NAME`, `NEWSLETTER_ACCENT_COLOR`, `NEWSLETTER_TOPIC`, `NEWSLETTER_CONSENT_VERSION` | | Name, Farbe, Texte, Stand des Einwilligungstexts |
| `NEWSLETTER_TRUSTED_PROXIES` | | Adresse, von der der Proxy beim Programm ankommt (Schritt 4) |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS` | | Postausgang; für den Probelauf Mailpit aus dem Stack lassen (Swarm: `SMTP_PASS` als Secret) |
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
curl -i http://127.0.0.1:<NEWSLETTER_PORT>/ready     # 200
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

1. In `.env` `NEWSLETTER_MCP_HTTP=an` setzen, dann `C up -d app`. Im Log steht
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
2. In `.env` `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS`, `SMTP_TLS`, `SMTP_FROM` und die
   Mengengrenzen eintragen.
3. Nur Programm und Datenbank starten (ohne Mailpit): `C up -d app db`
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

Die Checkliste für den Montag (mit den Haken zum Import) steht oben: [Checkliste Mo 7.12.](#checkliste-mo-712).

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
git pull --ff-only                               # Betriebsdateien aus deploy
# NEWSLETTER_IMAGE_TAG in .env auf den neuen Tag setzen (sha-<kurz> aus GHCR)
C up -d app
```

## Rückweg

**Erste Einrichtung geht schief:** `C stop` (Daten bleiben erhalten) und im Proxy den Eintrag entfernen. Das
bisherige Verfahren läuft unverändert weiter.

**Assistenten-Zugang abschalten:** `NEWSLETTER_MCP_HTTP` in `.env` leeren oder auf `aus` setzen, dann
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
- **Leser-IP:** Über das Routing Mesh kommt der Proxy aus dem Netz `ingress` beim Programm an. Dieses Netz in
  `NEWSLETTER_TRUSTED_PROXIES` eintragen (`setup.sh --trusted-proxies`):
  `docker network inspect ingress --format '{{(index .IPAM.Config 0).Subnet}}'` (meist `10.0.0.0/24`).
- **Port von außen sperren:** Swarm veröffentlicht auf allen Schnittstellen, und Docker umgeht `ufw`. Sonst kann
  jemand den Port direkt aufrufen und eine fremde Leser-IP vortäuschen. Regel in der Kette `DOCKER-USER`, z. B.
  `iptables -I DOCKER-USER -i <äußere Schnittstelle> -p tcp --dport 38090 -j DROP` (wie bei Todolino auf 38080).
- Externe MariaDB: Datenbank und Nutzer anlegen, z. B.
  `CREATE DATABASE newsletter; CREATE USER 'newsletter'@'%' IDENTIFIED BY '<passwort>'; GRANT ALL ON newsletter.* TO 'newsletter'@'%';`
- Die Punkte aus „Vorher klären“ oben (Adresse, Postausgang, Absender, Prüfadressen).

### Erstinstallation

```sh
git clone --branch deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter
cd /srv/newsletter
deploy/swarm/setup.sh --dry-run --tag sha-<kurz>   # fragt alles ab, zeigt .env, Secrets und update.sh-Trockenlauf
deploy/swarm/setup.sh --tag sha-<kurz>             # legt .env (0600) und die Secrets an, dann update.sh
```

`setup.sh` fragt öffentliche Adresse, Absender, Postausgang, Prüfadressen, Host-Port (`NEWSLETTER_SWARM_PORT`),
Netz des Proxys (`NEWSLETTER_TRUSTED_PROXIES`), Sicherungsbefehl und die Datenbank ab; Passwörter verdeckt. Daraus entstehen die
`.env` im Projektordner und die Secrets `newsletter_database_url` (Passwort URL-kodiert, `?ssl-mode=required` bei
`--db-tls an`, Standard), `newsletter_smtp_pass` sowie `newsletter_website_key` und `newsletter_turnstile_secret`
(Website-Anbindung über die PHP-Bibliothek: Schlüssel aus `--website-key-file`, z. B. `openssl rand -hex 32`, und
der geheime Turnstile-Schlüssel der Website aus `--turnstile-secret-file`; ohne beide eine leere Zeile, die
Anbindung ist dann aus). Passwörter stehen nie in der `.env`. Danach zeigt es den
Trockenlauf von `update.sh` und rollt nach Rückfrage aus. Eine vorhandene `.env` oder vorhandene Secrets
überschreibt es nie; bricht ein Lauf nach dem Anlegen der Secrets ab, geht es mit `--keep-secrets` weiter.

Ohne Rückfrage (alle Angaben als Optionen, Passwörter aus Dateien mit Modus 600; `--help` listet alle):

```sh
deploy/swarm/setup.sh --yes --tag sha-<kurz> \
  --public-url https://newsletter.example.test --sender-name "Beispielpraxis" \
  --smtp-from newsletter@example.test --smtp-host smtp.example.test --smtp-user newsletter@example.test \
  --smtp-password-file /root/newsletter-smtp-pw --report-to pruefer@example.test \
  --test-addresses pruefer@example.test --port 38090 --trusted-proxies 10.0.0.0/24 \
  --db-host db.example.test --db-password-file /root/newsletter-db-pw \
  --website-key-file /root/newsletter-website-key --turnstile-secret-file /root/newsletter-turnstile \
  --admin-email verwaltung@example.test --admin-name "Verwaltung"
```

`--admin-email`/`--admin-name` legen nach dem Ausrollen den ersten Verwalter an (Einrichtungslink für einen
Passkey, 60 Minuten gültig); ohne sie nennt `setup.sh` den Befehl als nächsten Schritt.

Handweg (gleiches Ergebnis, nur wenn `setup.sh` nicht passt):

```sh
cp .env.example .env && chmod 600 .env       # Werte setzen; Werte mit Leerzeichen in Anführungszeichen
printf '%s' 'mysql://newsletter:<passwort>@<db-host>:3306/newsletter' | docker secret create newsletter_database_url -
printf '%s' '<smtp-passwort>' | docker secret create newsletter_smtp_pass -
docker secret create newsletter_website_key /root/newsletter-website-key        # ohne Website-Anbindung: printf '\n' | … -
docker secret create newsletter_turnstile_secret /root/newsletter-turnstile     # ebenso
deploy/swarm/settings.sh --check
deploy/swarm/update.sh --dry-run --tag sha-<kurz> && deploy/swarm/update.sh --tag sha-<kurz>
```

Für den Probelauf ohne echten Versand den Postausgang auf einen Mailpit zeigen lassen (`--smtp-host <mailpit>
--smtp-port 1025 --smtp-tls none`, ohne Benutzer) und erst nach Schritt 5 („Durchklicken“) auf den echten
Postausgang umstellen (Schritt 7, Werte mit `settings.sh`, siehe „Einstellungen ändern“).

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
deploy/swarm/settings.sh --set SMTP_HOST=smtp.example.test --set SMTP_TLS=required   # ohne Menü
deploy/swarm/settings.sh --check                    # gesamte .env prüfen
deploy/swarm/update.sh --redeploy --dry-run         # zeigt, was ausgerollt würde
deploy/swarm/update.sh --redeploy                   # gleicher Stand, neue Werte, rollierend, ohne Migration
```

`settings.sh` prüft Typ und Grenzen (Tabelle `deploy/swarm/config-registry.tsv`, Erklärungen mit `--info KEY`),
lehnt unbekannte Variablen und Geheimnisse ab, setzt Werte mit Leerzeichen in Anführungszeichen und speichert atomar
mit Modus 0600; vorher entsteht `.env.bak.JJJJMMTT-HHMMSS`. `--set` rollt nie aus; im Menü rollt „Anwenden“ erst
nach Bestätigung aus (`update.sh --redeploy`). Secrets ändern: [BETRIEB.md](BETRIEB.md#secrets-nie-in-env).

### Update

```sh
cd /srv/newsletter && git pull --ff-only            # Betriebsdateien aus deploy
deploy/swarm/update.sh --dry-run                    # Änderungsliste, Schritte
deploy/swarm/update.sh                              # Backup -> Migration -> rollierend (start-first) -> /ready
```

Scheitert der Healthcheck des neuen Stands, rollt Swarm von selbst zurück (`failure_action: rollback`) und
`update.sh` bricht mit Fehler ab.

### Rückweg

- **Update zurücknehmen:** `deploy/swarm/update.sh --rollback` setzt auf `NEWSLETTER_IMAGE_TAG_PREVIOUS` zurück,
  ohne Migration. Das geht, weil Migrationen expand/contract sind und `/ready` neuere Migrationen duldet.
- **Auf einen bestimmten Stand:** `deploy/swarm/update.sh --rollback --tag sha-<kurz>`.
- **Daten kaputt:** Stack anhalten (`docker service scale newsletter_app=0`), Datenbank aus der Sicherung
  zurückspielen (leere Datenbank, dann den Dump einspielen), danach `update.sh --rollback --tag <Stand der Sicherung>`.
- **Swarm-Weg ganz zurücknehmen:** `docker stack rm newsletter` (die Datenbank bleibt), im Proxy den Eintrag
  entfernen; das bisherige Verfahren läuft unverändert weiter.

### Sicherung

- `NEWSLETTER_BACKUP_COMMAND` in `.env` läuft vor jedem Update, z. B.
  `NEWSLETTER_BACKUP_COMMAND='mariadb-dump --single-transaction -h <db-host> -u newsletter -p"$(cat /root/newsletter-db-pw)" newsletter | gzip > /srv/newsletter/backups/vor-update-$(date +%F-%H%M).sql.gz'`
  (in einfachen Anführungszeichen, denn `update.sh` liest `.env` als Shell-Datei; `settings.sh --set` und
  `setup.sh --backup-command` schreiben das so)
  (`backups/` ist im Branch `deploy` ignoriert). Ohne Eintrag fragt `update.sh` nach, ob von Hand gesichert wurde.
- Zusätzlich täglich per cron; die Dumps enthalten Personendaten: verschlüsselt und außerhalb des Servers
  aufbewahren. Wiederherstellung einmal je Quartal proben und in `docs/BETRIEB.md` eintragen.

### Änderungen auf dem Server

Nie im Checkout ändern: `update.sh` verweigert das Update bei lokalen Änderungen. Stattdessen auf einen Branch
`server/<host>-<datum>` committen, pushen und als Pull Request gegen `main` öffnen; nach dem Merge kommt die
Änderung über den Branch `deploy` zurück.

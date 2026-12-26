# Betrieb

Schritt für Schritt (Erstinstallation, Smoke, Rückweg): [Deploy-Anleitung, Abschnitt Swarm](deploy-anleitung.md#swarm).
Hier stehen nur die Werte des Projekts.

## Voraussetzungen

- Docker Swarm, kein vorhandenes Netz nötig (wie Todolino). Die App ist auf dem Host-Port `NEWSLETTER_SWARM_PORT`
  (Standard 38090, Routing Mesh) veröffentlicht; der TLS-Proxy des Servers (TLS 1.3, X25519MLKEM768) leitet auf
  `http://127.0.0.1:38090` und setzt `X-Forwarded-For`. Das Netz `ingress` gilt als privates Netz automatisch als
  Proxy (ein öffentliches Netz: Verwaltung „Server“ › „Zusätzliche Proxys“). Den Port von außen sperren
  (`sudo deploy/swarm/firewall.sh block`; Docker umgeht `ufw`), sonst ließe sich die Leser-IP per direktem Aufruf vortäuschen.
- MariaDB (extern). Die Verbindung ist ohne TLS, also nur über ein vertrauenswürdiges Netz. Datenbank und Benutzer
  legt `setup.sh` auf Wunsch an.
- Postausgang mit SPF und DKIM für die Absenderdomain. Eingetragen wird er nach der Erstinstallation in der
  Verwaltung unter „Mailserver“ (Server, Port, Verschlüsselung, Zugang, Absender, Grenzen), nicht in `.env`.

## Erstinstallation und Einstellungen

- Erstinstallation: `deploy/swarm/setup.sh` (fragt Adresse, Datenbank und erste Person mit Zugang;
  legt `.env` mit Modus 0600 und die Secrets an, erzeugt den Schlüssel für die Geheimnisse in der Datenbank, rollt mit
  `update.sh` aus). Erst `--dry-run`; vorhandene `.env` oder Secrets bleiben unangetastet. Danach in der Verwaltung
  den ersten Mailserver anlegen und „Test-Mail an mich“ schicken. Unter „Einstellungen“ die Empfänger des
  Versandberichts und die Prüfadressen für Test-Mails eintragen (die stehen nicht in `.env`).
- Bestehende Installation: **Update nur ab v0.12.0; ältere Installationen zuerst auf v0.16.0** (dort läuft die Übernahme
  alter `.env`-Werte, `SMTP_*`, Absender, Grenzen, Adressen und `<STACK>_database_url`). Ab v0.12.0 keine Handarbeit
  beim Update. Zeilen, die die Übernahme früher gebraucht hat (`SMTP_*`, `NEWSLETTER_SENDER_NAME`,
  `NEWSLETTER_SEND_PER_*`, Adressen, Texte, Farbe, Website-Schlüssel und Ähnliches), liest das Programm nicht mehr.
  Sie schaden nicht: `settings.sh --check` nennt sie als Hinweis, der Menüpunkt „Alte Zeilen aufräumen“ (oder
  `settings.sh --cleanup`) nimmt sie mit Sicherung aus der `.env`; `update.sh` bietet das einmal an. Das Secret `<STACK>_smtp_pass` ist nicht mehr eingebunden und kann mit `docker secret rm` weg.
- Werte ändern: `deploy/swarm/settings.sh` (Menü) oder `settings.sh --set KEY=WERT`, prüfen mit `--check`. Vor
  jedem Speichern entsteht `.env.bak.JJJJMMTT-HHMMSS`. Wirksam erst nach `deploy/swarm/update.sh --redeploy`
  (gleicher Stand; Migration nur bei neuen Datenbank-Angaben). Typen, Grenzen und Defaults: `deploy/swarm/config-registry.tsv`.
- `settings.sh` bietet nur an, was das Programm aus der `.env` liest. Texte, Farbe, Mailserver, Adressen, Website-Schlüssel
  und die Schalter der Seite „Server“ ändert man in der Verwaltung; alte Einträge in `.env` entfernt `--unset KEY`.

## Secrets (nie in `.env`)

| Secret | Inhalt |
|---|---|
| `<STACK>_db_password` | Passwort des Datenbank-Benutzers. Host, Port, Name und Benutzer stehen in `.env` (`DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`); die Verbindung ist ohne TLS |
| `<STACK>_encryption_key` | Schlüssel für die Geheimnisse in der Datenbank: Mailserver-Passwörter, Claude-Schlüssel, Website-Schlüssel, Turnstile Secret Keys, DKIM-Schlüssel der Absender und die Geheimnisse der zweiten Anmeldestufe (Authenticator-App) (`openssl rand -base64 32`, legt `setup.sh` bzw. `update.sh` an). Nie löschen, ersetzen nur mit `settings.sh --rotate`: ohne ihn ist nichts davon mehr lesbar und alles muss neu eingegeben oder erzeugt werden (bei DKIM auch mit neuem DNS-Eintrag; die zweite Stufe schaltet man mit `newsletter benutzer zweistufig-aus --email <Adresse>` im App-Container ab und richtet sie neu ein). Gehört zur Sicherung (getrennt vom Datenbank-Dump aufbewahren) |

### Wer erzeugt was

| Geheimnis | Woher | Ändern |
|---|---|---|
| DB-Passwort (Swarm) | verdeckte Eingabe in `setup.sh`. Legt das Skript den Benutzer selbst an, erzeugt es das Passwort | auf dem Datenbankserver ändern, dann `settings.sh --secret DB_PASSWORD` |
| DB-Passwörter (Compose) | `setup.sh` erzeugt sie | `deploy/compose/settings.sh --rotate MARIADB_PASSWORD` |
| Schlüssel für die Geheimnisse in der Datenbank | `setup.sh` erzeugt ihn | `settings.sh --rotate NEWSLETTER_ENCRYPTION_KEY` |
| Website-Schlüssel | die Verwaltung erzeugt die Schlüsseldatei („Domains & Website“, „Adresse in E-Mails“) | in der Verwaltung |
| Turnstile „Secret Key“ | kommt von Cloudflare (Turnstile → Widget) | in der Verwaltung am Formular (Seite „Formulare“) |
| SMTP-Passwort | kommt vom Mailanbieter | in der Verwaltung unter „Mailserver“ |

Selbst erzeugte Schlüssel stehen einmal in `schluessel-sichern.txt` neben der `.env` (0600): in die Sicherung bzw. den
Passwortspeicher übernehmen, dann die Datei löschen. Nach jedem Ändern: `update.sh --redeploy`.

Ändern (Datenbank, Passwörter, Schlüssel): `deploy/swarm/settings.sh` (Menü: „Datenbank“, „Passwörter“) oder

```sh
deploy/swarm/settings.sh --set DB_HOST=<server> --secret DB_PASSWORD   # fragt das Passwort verdeckt ab
deploy/swarm/update.sh --redeploy
```

Secrets sind unveränderlich: `settings.sh` legt ein neues an (`<STACK>_db_password_<Zeit>`), trägt seinen Namen in
`.env` ein (`*_SECRET`) und zeigt den Wert nie; das alte bleibt liegen (`docker secret rm`, wenn nichts mehr darauf
zurück soll). Bei neuen Datenbank-Angaben läuft zuerst der Migrationsjob; scheitert die Verbindung, bleibt die App wie
sie ist.

## Unterschiede zur Server-Vorlage

Wer andere Server nach derselben Vorlage betreibt, sucht hier vergeblich nach einigen Dateien und Secrets:

- **Passwort für den Mailversand als Secret:** in der Verwaltung unter „Mailserver“
- **Schlüssel für Claude als Secret:** in der Verwaltung unter „Server“ (nur für die KI-Hilfe, freiwillig)
- **Schlüssel für die Geheimnisse in der Datenbank (in der Vorlage `settings_key`):** `<STACK>_encryption_key`, Pflicht und schon in `stack.yaml`; beim Wechsel zusätzlich `<STACK>_encryption_key_old` (`stack.schluessel-alt.yaml`)
- **Start-Geheimnis für die erste Person (`bootstrap_token`):** gibt es nicht: `setup.sh` bzw. `admin.sh` gibt einen Link aus, mit dem die erste Person ihren Passkey einrichtet
- **Prüfskript als Swarm-Config:** nicht nötig: die Prüfung steckt im Programm (`newsletter healthcheck`)
- **Zusatz für einen festen Node (`stack.pinned.yaml`):** `stack.node.yaml`
- **S3-Ablage:** gibt es nicht: Bilder und Medien liegen in der Datenbank und damit in ihrer Sicherung
- **GitHub-App, OpenAI, Push-Mitteilungen:** gibt es nicht

Die Gründe je Punkt stehen im Quellrepo in
[docs/entscheidungen.md](https://github.com/MagicalWig34653/newsletter-rs/blob/main/docs/entscheidungen.md#2026-12-25--abweichungen-von-der-server-vorlage-karte-1a36b495)
(Eintrag „Abweichungen von der Server-Vorlage“).

## Abbild und Updates

**Release-Kanal** (`NEWSLETTER_RELEASE_CHANNEL` in `.env`, ändern mit `settings.sh --set`): `stable` nimmt das neueste
GitHub-Release (Abbild `1.2.3`) und holt die dazu passenden Skripte (Tag `deploy-1.2.3`), `rolling` den letzten Stand
von main (`sha-<kurz>`). Ein Release erscheint erst, wenn sein Abbild in der Registry liegt; fehlt es trotzdem,
sagt `update.sh` „Version X wird noch gebaut, bitte später erneut“ und ändert nichts. `setup.sh` fragt bei
der Erstinstallation vor dem Anlegen; später denselben Befehl erneut ausführen. Ohne die Zeile gilt bei der Erstinstallation `stable` (das erste Update
trägt das in die `.env` ein), bei bestehenden Installationen `rolling`. Der frühere Name
`NEWSLETTER_RELEASE_KANAL` wird weiter gelesen. Ein Wechsel auf `stable` geht nie auf einen älteren Stand
zurück: ist das neueste Release älter als das laufende Abbild, bleibt alles, bis das nächste erscheint.
`update.sh --tag` geht in beiden Kanälen. `update.sh` holt die neuen Betriebsdateien selbst, hält den Git-Ordner
klein und behält lokale Änderungen, die dem neuen Stand nicht widersprechen
(Deploy-Anleitung, [Betriebsdateien und Git-Ordner](deploy-anleitung.md#betriebsdateien-und-git-ordner)).

- Abbild `ghcr.io/magicalwig34653/newsletter-rs`, Tags `sha-<kurz>` und `latest` (jeder Push auf `main`), Releases
  `1.2.3` und `1.2`. In `.env` steht immer ein fester Tag (`sha-<kurz>` oder `1.2.3`), gesetzt von `update.sh`.
- Jedes Update: `deploy/swarm/update.sh --dry-run`, dann ohne. Rückweg: `deploy/swarm/update.sh --rollback`.
- Replikas: `NEWSLETTER_REPLICAS` (Standard 1, höchstens 10), bevorzugter Node: `NEWSLETTER_BEVORZUGTER_NODE` mit eigenem
  Dienst und eigenem Port (`NEWSLETTER_BEVORZUGT_PORT`, Standard 38091; Replikas `NEWSLETTER_BEVORZUGT_REPLICAS`), alle in
  `deploy/swarm/settings.sh`, dann `update.sh --redeploy`. Der Proxy ruft den bevorzugten Port zuerst, den allgemeinen nur
  als Ersatz (`backup`); beide Ports von außen sperren. Jede Replik zählt Anmeldedrosselung, Sperre nach falschen
  Anmeldungen, Mails je Stunde der Anmeldeseite und den Doppelklick-Schutz für sich: **Beim Wechsel auf den Ersatz (und
  zurück) beginnen diese Zähler neu**; die Grenze für die ganze Installation setzt das Ratelimit am Proxy
  (`deploy/proxy/nginx.conf.example`). Versand und Migration sind per Datenbank-Sperre geschützt.

Ob der Bestand zur Umstellung auf Rollen passt, prüft `update.sh` selbst mit dem neuen Abbild, bevor es umschaltet
(auch mit `--dry-run`). Passt er nicht, ändert sich nichts, und die Meldung nennt je Newsletter, was vorher zu klären ist.

## Deploy-Sperre (Swarm)

`update.sh` (auch `--rollback`) und das Speichern in `settings.sh` nehmen die Swarm-Config `<STACK>_deployment-lock`.
Ein zweiter Lauf bricht ab, nennt Skript, Benutzer, Rechner, PID und Zeit des ersten und ändert nichts. Ist Docker
nicht erreichbar (Dienst aus, kein Zugriff auf den Socket), wird ebenfalls nichts geändert. `--dry-run`, Compose und
Rechner ohne Swarm-Manager brauchen keine Sperre.

Nach einem harten Abbruch (`kill -9`, Rechner aus) bleibt die Sperre liegen. Erst prüfen, dass wirklich kein Lauf mehr
arbeitet (`docker config inspect <STACK>_deployment-lock` zeigt den Halter), dann entfernen:

```sh
docker config rm <STACK>_deployment-lock
```

## Backup und Wiederherstellung

- Vor jedem Update sichert `update.sh` selbst: `scripts/backup-db.sh` (Swarm, externe MariaDB) bzw.
  `deploy/compose/backup.sh`, nach `backups/`. `NEWSLETTER_BACKUP_COMMAND` in `.env` ersetzt das im Swarm und in Compose
  durch einen eigenen Befehl. Dazu jede Nacht: Frage in `setup.sh` bzw. `sudo scripts/daily-backup.sh` (Compose:
  `--compose`). Die Sicherung enthält Personendaten, also auch verschlüsselt außerhalb des Servers
  aufbewahren.
- Platz: Es bleiben die letzten 14 eingebauten Sicherungen (`NEWSLETTER_BACKUP_KEEP`, per `settings.sh --set`);
  Größe: `du -sh backups`. Sie liegen in `backups/` im Projektordner (nicht in Git, Modus 0700), weil `update.sh`,
  `healthcheck.sh` und `restore-db.sh` dort arbeiten und ein Update sie nie anfasst.
- Zurückspielen: `scripts/restore-db.sh <Ordner>` (Compose: `deploy/compose/restore.sh <Ordner>`), Einzelheiten in der
  Deploy-Anleitung, Abschnitt „Sicherung“.
- Wiederherstellung einmal je Quartal in eine leere Datenbank proben und das Datum hier eintragen: noch keine Probe.

## Endpunkte

- `/health`: Prozess lebt. `/ready`: Datenbank erreichbar, alle Migrationen des Abbilds eingespielt. `/healthz`:
  Alias von `/ready`. Der Healthcheck im Stack ruft `newsletter healthcheck` (prüft `/ready`).
- `/.well-known/newsletter-link-check`: Antwort für „Prüfen und speichern“ der Adresse in E-Mails; auf jeder Adresse.

## Adresse in E-Mails (Kunden-Unteradresse)

Je Kunde stellt die Verwaltung unter **Domains & Website → Adresse in E-Mails** ein, über welche Adresse die Links in Mails
an Leser laufen: wie bisher die Adresse des Systems oder eine eigene Unteradresse (`news.…`). Ein Formular kann
für seinen Bestätigungslink eine eigene Unteradresse haben; Abmeldelinks laufen immer über die Adresse des Kunden.

1. Der Kunde legt die Unteradresse per CNAME (oder A/AAAA) auf den Server.
2. Der Betreiber trägt sie im Reverse-Proxy ein, mit Zertifikat und `Host` unverändert weitergereicht
   (Beispiel am Ende von `deploy/proxy/nginx.conf.example`). Hinter einem zweiten Proxy zählt `X-Forwarded-Host`
   nur von Adressen, die unter „Server“ als Proxys gelten (private Netze und „Zusätzliche Proxys“).
3. In der Verwaltung „Prüfen und speichern“: Der Server ruft `https://<unteradresse>/.well-known/newsletter-link-check`
   auf und erkennt seine eigene Antwort. Erst danach verwenden neue Mails die Adresse.

Sobald ein Kunde eine Unteradresse hat, antwortet das Programm auf unbekannten Adressen nur noch mit 404
(`/health` und `/ready` bleiben offen). Auf einer Kunden-Adresse gibt es nur dessen öffentliche Seiten. Frühere
Unteradressen gelten für alte Mails weiter, bis sie in der Verwaltung entfernt werden.

**Seite auf der Website (Weg A):** `newsletter.php` aus `sdk/php/examples/` und den Ordner `sdk/php` (als
`newsletter-sdk`) auf die Website laden, die Schlüsseldatei aus der Verwaltung außerhalb des Web-Ordners ablegen
(`chmod 600`) und ihren Pfad in `newsletter.php` eintragen; dann in der Verwaltung die Adresse der Seite eintragen und
„Prüfen und speichern“.

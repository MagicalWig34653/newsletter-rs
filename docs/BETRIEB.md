# Betrieb

Regelwerk: `docs/regelwerk-server-projekte.md` im Orchestrator. Schritt für Schritt (Erstinstallation, Smoke,
Rückweg): [Deploy-Anleitung, Abschnitt Swarm](deploy-anleitung.md#swarm). Hier stehen nur die Werte des Projekts.

## Voraussetzungen

- Docker Swarm, kein vorhandenes Netz nötig (wie Todolino). Die App ist auf dem Host-Port `NEWSLETTER_SWARM_PORT`
  (Standard 38090, Routing Mesh) veröffentlicht; der TLS-Proxy des Servers (TLS 1.3, X25519MLKEM768) leitet auf
  `http://127.0.0.1:38090` und setzt `X-Forwarded-For`. `NEWSLETTER_TRUSTED_PROXIES` = Netz `ingress`
  (`docker network inspect ingress --format '{{(index .IPAM.Config 0).Subnet}}'`). Den Port von außen sperren
  (Kette `DOCKER-USER`, Docker umgeht `ufw`), sonst ließe sich die Leser-IP per direktem Aufruf vortäuschen.
- MariaDB (extern, möglichst mit TLS), Datenbank und Benutzer angelegt.
- Postausgang mit SPF und DKIM für die Absenderdomain. Eingetragen wird er nach der Erstinstallation in der
  Verwaltung unter „Mailserver“ (Server, Port, Verschlüsselung, Zugang, Absender, Grenzen), nicht in `.env`.

## Erstinstallation und Einstellungen

- Erstinstallation: `deploy/swarm/setup.sh` (fragt nur den Server ab: Stack, Abbild, Port, Adresse, Proxy-Netze,
  Datenbank, Schlüssel, erste Person mit Zugang; Ressourcen und Protokoll unter „Erweitert“; legt `.env` mit Modus 0600 und die Secrets an, erzeugt den Schlüssel der Mailserver-Passwörter, rollt mit
  `update.sh` aus). Erst `--dry-run`; vorhandene `.env` oder Secrets bleiben unangetastet. Danach in der Verwaltung
  den ersten Mailserver anlegen und „Test-Mail an mich“ schicken.
- Bestehende Installation (vor den Mailservern): keine Handarbeit. Das erste Update legt den fehlenden Schlüssel als
  Secret an und bindet `<STACK>_smtp_pass` weiter ein; der erste Start übernimmt `SMTP_*` samt Passwort, Absender und
  Grenzen aus `.env` einmalig als Standard-Mailserver. Danach „Test-Mail an mich“. Secret und `SMTP_*` erst nach dem
  ersten Versand entfernen ([Deploy-Anleitung](deploy-anleitung.md#swarm), auch der Rückweg).
- Anmeldeseite, Versand, Bericht- und Prüfadressen, Assistent und Website-Anbindung: in der Verwaltung unter
  „Einstellungen“, nicht auf dem Server. Alte Werte aus `.env` übernimmt der erste Start einmal; danach wirken die
  Zeilen nicht mehr (aufräumen mit `settings.sh --unset NAME`, erst wenn kein Rückweg mehr nötig ist).
- Server-Werte ändern: `deploy/swarm/settings.sh` (Menü) oder `settings.sh --set KEY=WERT`, prüfen mit `--check`. Vor
  jedem Speichern entsteht `.env.bak.JJJJMMTT-HHMMSS`. Wirksam erst nach `deploy/swarm/update.sh --redeploy`
  (gleicher Stand, ohne Migration). Typen, Grenzen und Defaults: `deploy/swarm/config-registry.tsv`.

## Secrets (nie in `.env`)

| Secret | Inhalt |
|---|---|
| `<STACK>_database_url` | `mysql://<nutzer>:<passwort>@<host>:3306/<datenbank>` (bei TLS `?ssl-mode=required` anhängen) |
| `<STACK>_encryption_key` | Schlüssel der Mailserver-Passwörter in der Datenbank (`openssl rand -base64 32`, legt `setup.sh` bzw. `update.sh` an). Nie löschen oder ersetzen: ohne ihn müssen alle Mailserver-Passwörter neu eingegeben werden. Gehört zur Sicherung (getrennt vom Datenbank-Dump aufbewahren) |
| `<STACK>_website_key`, `<STACK>_turnstile_secret` | Nur noch aus früheren Einrichtungen: `update.sh` bindet beide über `stack.website.yaml` ein, das Programm übernimmt sie einmal in die Verwaltung („Einstellungen“, Website-Anbindung, verschlüsselt). Neue Installationen legen sie nicht an. Entfernen erst nach dem ersten Versand mit dem neuen Stand (`docker service update --secret-rm <STACK>_website_key --secret-rm <STACK>_turnstile_secret --env-rm NEWSLETTER_WEBSITE_KEY_FILE --env-rm NEWSLETTER_TURNSTILE_SECRET_FILE <STACK>_app`, dann `docker secret rm …`) |

Anlegen: `printf '%s' '<wert>' | docker secret create newsletter_database_url -`. Ändern (Secrets sind
unveränderlich, kurze Pause): `docker stack rm newsletter`, Secret löschen und neu anlegen, dann im Projektordner
`set -a; . ./.env; set +a; docker stack deploy --with-registry-auth -c deploy/swarm/stack.yaml newsletter`.

## Abbild und Updates

- Abbild `ghcr.io/magicalwig34653/newsletter-rs`, Tags `sha-<kurz>` und `latest` (jeder Push auf `main`), Releases
  `1.2.3` und `1.2`. In `.env` steht immer ein fester Tag (`sha-<kurz>` oder `1.2.3`), gesetzt von `update.sh`.
- Jedes Update: `deploy/swarm/update.sh --dry-run`, dann ohne. Rückweg: `deploy/swarm/update.sh --rollback`.
- Eine Replik (Drosselung im Prozessspeicher, `docs/entscheidungen.md`).

## Backup und Wiederherstellung

- `NEWSLETTER_BACKUP_COMMAND` in `.env` erzeugt vor jedem Update einen Dump (z. B. `mariadb-dump` gegen die externe
  MariaDB in eine verschlüsselte Datei außerhalb des Servers). Dazu täglich per cron; enthält Personendaten.
- Wiederherstellung einmal je Quartal in eine leere Datenbank proben und das Datum hier eintragen: noch keine Probe.

## Endpunkte

- `/health`: Prozess lebt. `/ready`: Datenbank erreichbar, alle Migrationen des Abbilds eingespielt. `/healthz`:
  Alias von `/ready`. Der Healthcheck im Stack ruft `newsletter healthcheck` (prüft `/ready`).

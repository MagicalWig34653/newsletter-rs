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

- Erstinstallation: `deploy/swarm/setup.sh` (fragt nur Infrastruktur ab: Adresse, Datenbank, Prüfadressen, Port;
  legt `.env` mit Modus 0600 und die Secrets an, erzeugt den Schlüssel der Mailserver-Passwörter, rollt mit
  `update.sh` aus). Erst `--dry-run`; vorhandene `.env` oder Secrets bleiben unangetastet. Danach in der Verwaltung
  den ersten Mailserver anlegen und „Test-Mail an mich“ schicken.
- Bestehende Installation (vor den Mailservern): Das erste Update legt den fehlenden Schlüssel als Secret an; der
  erste Start übernimmt `SMTP_*`, Absender und Grenzen aus `.env` einmalig als Standard-Mailserver. Das Passwort
  (`<STACK>_smtp_pass`) bindet der Stack nicht mehr ein: es danach einmal in der Verwaltung unter „Mailserver“
  eintragen und die Test-Mail schicken; erst dann `<STACK>_smtp_pass` löschen und die `SMTP_*`-Werte aus `.env`
  entfernen.
- Werte ändern: `deploy/swarm/settings.sh` (Menü) oder `settings.sh --set KEY=WERT`, prüfen mit `--check`. Vor
  jedem Speichern entsteht `.env.bak.JJJJMMTT-HHMMSS`. Wirksam erst nach `deploy/swarm/update.sh --redeploy`
  (gleicher Stand, ohne Migration). Typen, Grenzen und Defaults: `deploy/swarm/config-registry.tsv`.

## Secrets (nie in `.env`)

| Secret | Inhalt |
|---|---|
| `<STACK>_database_url` | `mysql://<nutzer>:<passwort>@<host>:3306/<datenbank>` (bei TLS `?ssl-mode=required` anhängen) |
| `<STACK>_encryption_key` | Schlüssel der Mailserver-Passwörter in der Datenbank (`openssl rand -base64 32`, legt `setup.sh` bzw. `update.sh` an). Nie löschen oder ersetzen: ohne ihn müssen alle Mailserver-Passwörter neu eingegeben werden. Gehört zur Sicherung (getrennt vom Datenbank-Dump aufbewahren) |
| `<STACK>_website_key` | Schlüssel der Website-Anbindung (PHP-Bibliothek `sdk/php`, mindestens 32 Zeichen); eine leere Zeile = aus |
| `<STACK>_turnstile_secret` | Geheimer Turnstile-Schlüssel des Formulars der Website; eine leere Zeile = aus |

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

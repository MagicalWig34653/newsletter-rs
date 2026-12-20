# Branch deploy

Nur Betriebsdateien, erzeugt aus `main` (`.github/workflows/deploy-branch.yml`). Nicht hier entwickeln.
Alle Skripte haben eine Terminal-Oberfläche (`whiptail`, sonst Zeilenmodus) und laufen ohne Terminal mit Optionen
(`--help`, `--yes`, `--no-tui`). Ausführlich: `docs/deploy-anleitung.md`; Werte, Secrets, Sicherung: `docs/BETRIEB.md`.

## Mit Docker Compose (alles in einem: App, Datenbank, Test-Mailserver)

```
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter
deploy/compose/setup.sh
deploy/compose/healthcheck.sh
```

`setup.sh` fragt nur: öffentliche Adresse und die E-Mail-Adresse der ersten Person mit Zugang. Passwörter und den
Schlüssel der Mailserver-Passwörter erzeugt es selbst (`.env`, Modus 0600, mitsichern), startet alles und legt den
ersten Zugang an. Den TLS-Proxy davor zeigt `deploy/proxy/nginx.conf.example`.

## Mit Docker Swarm (externe MariaDB, Docker-Secrets)

```
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter
deploy/swarm/setup.sh
deploy/swarm/healthcheck.sh
```

Drei Fragen: Adresse, Datenbank (Host und Passwort), erste Person mit Zugang. `setup.sh` legt die Secrets an,
darunter `newsletter_encryption_key` (Schlüssel der Mailserver-Passwörter, nie löschen). Die App läuft auf dem
Host-Port `NEWSLETTER_SWARM_PORT` (Standard 38090); der TLS-Proxy leitet auf `http://127.0.0.1:38090`.
Ohne Rückfrage: `setup.sh --yes --domain …` und weitere Optionen (`setup.sh --help`).

## Postausgang und Absender

Nicht in `.env`: Nach der ersten Anmeldung in der Verwaltung unter „Mailserver“ anlegen und „Test-Mail an mich“
schicken. Bis dahin gehen keine Mails hinaus.

## Danach

- Einstellungen: `deploy/<swarm|compose>/settings.sh` (Menü) oder `settings.sh --set KEY=WERT`, dann `update.sh --redeploy`.
- Neue Skripte und Vorlage holen: `scripts/pull-deploy.sh` (nur der Branch `deploy`, ohne Geschichte; kein `git pull`).
- Update: `update.sh` zeigt „Was ist neu“, fragt einmal nach, sichert und rollt aus (`--dry-run` zeigt nur). Rückweg: `update.sh --rollback`.
- Zustand und Version: `healthcheck.sh`. Weitere Zugänge: `admin.sh anlegen --email … --name …`.
- Sicherung: `scripts/backup-db.sh` (Compose: `deploy/compose/backup.sh`), nach `backups/`, `--keep N`; zurück mit
  `scripts/restore-db.sh <Ordner>` (Compose: `deploy/compose/restore.sh <Ordner>`), nach Bestätigung.

Bash 4.4 oder neuer; für die Oberfläche `whiptail` (`apt install whiptail`). Die Tabellen
`deploy/swarm/config-registry.tsv` und `config-help.tsv` gehören zu `settings.sh`.

Änderungen auf dem Server (z. B. Stack-Anpassung): auf einen Branch `server/<host>-<datum>` committen, pushen und
als Pull Request gegen `main` öffnen. Erst nach dem Merge kommen sie über diesen Branch zurück; `update.sh` verweigert
das Update, solange der Checkout lokale Änderungen hat.

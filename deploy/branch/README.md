# Branch deploy

Nur Betriebsdateien, erzeugt aus `main` (`.github/workflows/deploy-branch.yml`). Nicht hier entwickeln.
Vollständige Schritte: `docs/deploy-anleitung.md`, Abschnitt „Swarm“; Werte, Secrets und Sicherung: `docs/BETRIEB.md`.

1. `git clone --branch deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter`
2. `deploy/swarm/setup.sh --dry-run --tag sha-<kurz>`, danach ohne `--dry-run`: fragt die Werte ab, legt `.env`
   (Modus 0600) und die Secrets `newsletter_database_url`, `newsletter_smtp_pass`,
   `newsletter_website_key` und `newsletter_turnstile_secret` (Website-Anbindung, leer = aus) an und rollt mit `update.sh` aus.
   Fehlt das Overlay-Netz `proxy`, legt `setup.sh` es an; danach den zentralen Proxy anschließen
   (`docker service update --network-add proxy <Dienst des Proxys>`). Ein Netz `proxy`, das kein Overlay-Netz ist,
   führt zum Abbruch ohne Änderung (Deploy-Anleitung, Swarm/Vorher).
   Ohne Rückfrage: `--yes` und alle Angaben als Optionen (`setup.sh --help`). Handweg: Deploy-Anleitung.
3. Erster Verwalter: `setup.sh` nennt den Befehl `newsletter benutzer anlegen` (oder gleich mit `--admin-email`).
4. Werte ändern: `deploy/swarm/settings.sh` (Menü) oder `settings.sh --set KEY=WERT`, dann
   `deploy/swarm/update.sh --redeploy`. Prüfen: `settings.sh --check`.
5. Update: `deploy/swarm/update.sh --dry-run`, danach ohne (ohne `--tag`: der Build hinter `latest`)
6. Rückweg: `deploy/swarm/update.sh --rollback`

`settings.sh` und `setup.sh` brauchen Bash 4.4 oder neuer und für das Menü `whiptail` (`apt install whiptail`).
Die Tabellen `deploy/swarm/config-registry.tsv` und `config-help.tsv` gehören dazu.

Ohne Swarm (zweiter Weg): `deploy/compose/compose.yaml` liest dieselbe `.env`; Aufrufe stehen im Kopf der Datei.

Änderungen auf dem Server (z. B. Stack-Anpassung): auf einen Branch `server/<host>-<datum>` committen, pushen und
als Pull Request gegen `main` öffnen. Erst nach dem Merge kommen sie über diesen Branch zurück; `update.sh` verweigert
das Update, solange der Checkout lokale Änderungen hat.

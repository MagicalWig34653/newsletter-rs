# Branch deploy

Nur Betriebsdateien, erzeugt aus `main` (`.github/workflows/deploy-branch.yml`). Nicht hier entwickeln.
Vollständige Schritte: `docs/deploy-anleitung.md`, Abschnitt „Swarm“; Werte, Secrets und Sicherung: `docs/BETRIEB.md`.

1. `git clone --branch deploy https://github.com/MagicalWig34653/newsletter-rs.git /srv/newsletter && cd /srv/newsletter`
2. `cp .env.example .env && chmod 600 .env` und Werte setzen (Geheimnisse als `docker secret create`, nicht in `.env`)
3. `deploy/swarm/update.sh --dry-run --tag sha-<kurz>`, danach ohne `--dry-run` (ohne `--tag`: der Build hinter `latest`)
4. Rückweg: `deploy/swarm/update.sh --rollback`

Ohne Swarm (zweiter Weg): `deploy/compose/compose.yaml` liest dieselbe `.env`; Aufrufe stehen im Kopf der Datei.

Änderungen auf dem Server (z. B. Stack-Anpassung): auf einen Branch `server/<host>-<datum>` committen, pushen und
als Pull Request gegen `main` öffnen. Erst nach dem Merge kommen sie über diesen Branch zurück; `update.sh` verweigert
das Update, solange der Checkout lokale Änderungen hat.

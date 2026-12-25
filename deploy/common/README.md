# Gemeinsamer Teil der Update-Skripte

Quelle für alle Deploy-Branches (newsletter-rs, torwache, thermoctl-fleet, turaco, weather-backend, form-backend,
lab-hub, timetrack-backend, todo). Geändert wird nur hier.

- `deploy-common.sh`: gemeinsame Optionen und Meldungen, Betriebsdateien holen (nur Branch `deploy`, Tiefe 1),
  lokale Änderungen abgleichen, Git-Ordner verkleinern, einmal neu starten.
- `check-drift.sh`: Abweichungsprüfung für die CI der übernehmenden Repos.
- `MANIFEST.sha256`: Prüfsummen. Nach jeder Änderung neu erzeugen:
  `cd deploy/common && shasum -a 256 deploy-common.sh check-drift.sh > MANIFEST.sha256`

## In ein anderes Repo übernehmen

1. Den ganzen Ordner nach `deploy/common/` kopieren und in den Branch `deploy` mit exportieren.
2. `update.sh` wie im Kopf von `deploy-common.sh` aufbauen. Migrationen, Datenbank und Dienste bleiben im Projekt.
3. In die CI:

   ```yaml
   - run: shellcheck deploy/common/*.sh
   - run: sh deploy/common/check-drift.sh
   ```

Ändert sich die Quelle auf `main`, wird die CI der Kopien rot, bis sie nachgezogen sind. Das ist Absicht.

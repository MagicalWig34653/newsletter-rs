# CI

Warum so: `docs/entscheidungen.md`, „Weniger CI-Läufe“ (Karte 5974F6C5).

| Workflow | Läuft bei | Neuer Lauf bricht den älteren ab |
|---|---|---|
| `ci.yml` | Pull Request, Push auf `main`, von Hand | ja, je PR bzw. Branch |
| `image.yml` (amd64 + arm64) | Push auf `main`, Release-Tag, von Hand | ja, außer auf `main` |
| `deploy-branch.yml` | Push auf `main` mit geänderten Betriebsdateien; je Release von `image.yml` aufgerufen | ja |

## Release

Versionsabschnitt in `CHANGELOG.md` per PR mergen, dann in dieser Reihenfolge (erst der Entwurf, dann der Tag):

```sh
gh release create vX.Y.Z --draft --target <SHA auf main> --title vX.Y.Z --notes-file <Notizen>
git push origin <SHA auf main>:refs/tags/vX.Y.Z
```

Der Tag startet `image.yml`: Abbild bauen und prüfen, Manifest in die Registry, dann Tag `deploy-X.Y.Z`, zuletzt
veröffentlicht der Lauf den Entwurf (etwa 25 Minuten). Den Release nie selbst veröffentlichen: Bis dahin sieht
`update.sh` ihn nicht. Scheitert der Lauf, bleibt er Entwurf; „Re-run failed jobs“ holt den Rest nach.

## Aufteilung

- `ci.yml`: `test` (Rust), `scripts` (Betriebsskripte), `gitleaks` und `e2e` in vier Jobs nebeneinander
  (`E2E_PART`: `rust`, `browser-core`, `browser-admin`, `browser-content`). Lokal läuft ohne `E2E_PART` alles.
  Eine neue Browser-Suite gehört in genau einen Teil von `scripts/e2e.sh`; `scripts/test-e2e-parts.sh` prüft, dass
  die Teile zusammen den vollen Lauf ergeben.
- `image.yml`: je Plattform nativ; der Swarm-Smoke läuft in zwei Hälften nebeneinander (`SMOKE_PART=install` und
  `upgrade`, je eigener Wegwerf-Swarm).
- Caches speichert nur `main`; alle anderen Läufe lesen sie (GitHub gibt 10 GB je Repo).

## Auslöser

- Entwurfs-PRs bekommen nur `test`, `scripts` und `gitleaks`; `e2e` startet mit „Ready for review“.
- Branches ohne PR lösen nichts aus. Zeitpläne (`schedule`) gibt es keine.
- Vor dem Push von Workflow-Änderungen: `actionlint` (muss ohne Meldung durchlaufen).
- `gitleaks` prüft die Historie aller Branches: ein Fund auf einem Branch färbt jeden PR rot. Falschmeldungen
  stehen mit Begründung in `.gitleaksignore`.

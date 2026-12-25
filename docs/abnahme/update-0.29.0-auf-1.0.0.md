# Update von 0.29.0 auf 1.0.0 und zurück – Probe vom 2026-12-24

Lauf von `scripts/update-probe-1.0.py --from=v0.29.0` auf GitHub (linux/amd64, Lauf 51638761352, Commit `7199aefc`,
nur Mailpit und Testdaten). Altes Abbild: das veröffentlichte 0.29.0 (`ghcr.io/magicalwig34653/newsletter-rs:sha-69cfef3`).
Neues Abbild: aus dem Commit des Laufs gebaut.

Ergebnis: **bestanden**, mit Compose und im Wegwerf-Swarm (`--swarm`). Ablauf je Weg:

1. 0.29.0 installieren und mit Testdaten füllen (auch die veröffentlichte Anmeldeseite).
2. Auf 1.0.0 aktualisieren.
3. Zurück auf 0.29.0 mit `deploy/compose/update.sh --rollback` bzw. `deploy/swarm/update.sh --rollback`.
4. Ein zweites Mal auf 1.0.0 aktualisieren.

Nach jedem Schritt sind Empfänger, Einwilligungs-Nachweise samt Historie, Versände (auch der geplante), Zustellungen,
Formulare, Tags und Rollen, Zugänge, Mailserver und Absender, Vorlagen und Medien, Einstellungen, die Texte der
Anmeldeseite und schon verschickte Links unverändert, und ein neuer Versand kommt genau einmal an.

Gegenüber 0.29.0 gibt es keine neue Datenbankänderung.

# Entscheidungen

Neueste zuerst: Datum, Entscheidung, Grund.

- **22.12.2026 – DKIM-Unterschriften prüft in den Tests ein fremder Prüfer** (`mail-auth`, nur Test-Abhängigkeit,
  `tests/gemeinsam/dkim_check.rs`), auch nach dem SMTP-Weg gegen Mailpit. Grund: Der eigene Nachbau im Test hatte
  denselben Fehler wie die Unterschrift (Leerzeichen am Zeilenanfang entfernt) und war deshalb grün.

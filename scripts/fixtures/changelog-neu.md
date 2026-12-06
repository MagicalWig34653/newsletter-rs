# Änderungen

## [0.2.0] – 2026-12-20

### Breaking
- Die Bestätigungs-Mail heißt jetzt „Bitte bestätigen Sie Ihre Anmeldung“; Vorlagen, die den alten Betreff
  suchen, müssen angepasst werden.

### Handgriffe
- Vor dem Update einmal `NEWSLETTER_BEISPIEL_WERT` in der `.env` setzen (`settings.sh`, Gruppe Versand).
- Die Migration 0015 baut einen Index auf; bei großen Listen dauert der Start einige Minuten.

### Neu
- Der Versandbericht zeigt die Zustellquote je Stunde.
- Die Verwaltung merkt sich die zuletzt geöffnete Seite.

## [0.1.0] – 2026-12-03

### Neu
- Anmeldung mit Double-Opt-in, Abmeldung, Versand mit Drosselung und Verwalter-Oberfläche.

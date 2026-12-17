#!/usr/bin/env bash
# Screenshots aller Seiten der Verwalter-Oberfläche nach docs/bilder/verwaltung/ (hell/dunkel, Desktop/Handy).
# Startet das Programm mit eigener MariaDB und eigenem Mailpit (nur Testdaten unter example.test) und räumt
# danach nur diese Container ab. Braucht Docker, Rust und Node; make bilder-verwaltung baut vorher die Oberfläche.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/verwaltung}
bilder_rahmen newsletter-rs-bilder-verw

# Wie ein echter Mailserver: Adressen unter alt.example.test gibt es nicht (Fehlschläge im Bericht).
bilder_dienste --smtp-allowed-recipients '^[^@]+@example\.test$'
# Vertrauen in den Proxy: jede Test-Anmeldung bekommt eine eigene Absender-IP (Drosselung).
# Grenzen stimmig und klein: Der erste Versand (8 Mails) passt hinein, der zweite bleibt mitten im Lauf stehen.
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" \
  NEWSLETTER_SEND_PER_MINUTE=12 NEWSLETTER_SEND_PER_HOUR=12 NEWSLETTER_SEND_PER_DAY=500 NEWSLETTER_MCP_HTTP=an
VERWALTER_LINK=$(verwalter_link chef@example.test)
# Das Mailchimp-ZIP der Testdateien je Durchlauf mit eigenen Adressen.
python3 -I - tests/fixtures/mailchimp/audience_export.zip "$TMP/zips" <<'PY'
import os, sys, zipfile
quelle, ziel = sys.argv[1:]
for lauf in ["hell-desktop", "hell-handy", "dunkel-desktop", "dunkel-handy"]:
    os.makedirs(f"{ziel}/{lauf}")
    with zipfile.ZipFile(quelle) as q, zipfile.ZipFile(f"{ziel}/{lauf}/audience_export.zip", "w", zipfile.ZIP_DEFLATED) as z:
        for e in q.infolist():
            z.writestr(e.filename, q.read(e).replace(b"zip-", f"zip-{lauf}-".encode()))
PY
echo "Screenshots nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT ZIPS=$TMP/zips VERWALTER_LINK=$VERWALTER_LINK DB_CONTAINER=$DB_NAME node "$ROOT/scripts/bilder-verwaltung.mjs" ||
  { tail -40 "$TMP/app.log"; exit 1; }

# Prüfliste: jedes erwartete Bild muss in diesem Lauf neu geschrieben worden sein.
SEITEN="anmelden anmelden-fehlgeschlagen anmelden-gesperrt bestaetigen bestaetigen-abgebrochen
  konto-name konto-adresse-gesendet anmeldeadresse-bestaetigen kein-passkey einrichten einrichten-link-ungueltig uebersicht empfaenger
  empfaenger-einzeln entwuerfe versaende versand-neu versand-entwurf versand-getestet versand-code-falsch versand-laeuft
  versand-angehalten versand-bericht versand-freigegeben empfaenger-leer empfaenger-seite-2 import import-leer
  import-laden import-fehler import-erfolg personen gruppen protokoll einstellungen einstellungen-fehler einstellungen-gespeichert anmeldeseite-neue-ueberschrift server konto empfaenger-hinzufuegen
  dialog-abmelden dialog-einladen dialog-gruppen dialog-sperren darstellung passkey-hinzufuegen passkey-entfernen
  assistent-verbinden assistent-abgebrochen link-adresse-fehlt link-angefordert einrichten-erfolg konto-einzeln
  adresspflege-uebersicht nicht-freigegeben adresse-dialog adresse-fehler adresse-wartet adresse-abgelaufen
  adresse-bestaetigt adresse-bereinigt adresse-unbestaetigt adresse-protokoll
  gruppen-newsletter-alle gruppen-newsletter-auswahl gruppen-newsletter-fehler gruppen-newsletter-gespeichert gruppen-newsletter-rechte
  mail-rueckfrage-einladung mail-rueckfrage-einladung-konto mail-rueckfrage-einladung-schon-da mail-rueckfrage-link
  mail-rueckfrage-testmail mail-rueckfrage-anmeldeadresse mail-rueckfrage-empfaenger-neu mail-rueckfrage-empfaenger-offen mail-rueckfrage-empfaenger-abgemeldet mail-rueckfrage-empfaenger-bereinigt mail-rueckfrage-empfaenger-sperrfrist
  mail-rueckfrage-adresse-wechsel mail-rueckfrage-adresse-ersetzen mail-rueckfrage-mailserver
  vorschau-schmal vorschau-breit vorschau-text vorschau-ohne-html vorschau-mailserver vorschau-laedt vorschau-fehler"
for modus in hell dunkel; do
  for n in $SEITEN; do
    for f in "$OUT/$n-$modus.png" "$OUT/$n-$modus-handy.png"; do
      bild_neu "$f"
    done
  done
  for n in navigation adresspflege-navigation; do
    f=$OUT/$n-$modus-handy.png; bild_neu "$f"
  done
done
bilder_vollstaendig
echo "fertig."

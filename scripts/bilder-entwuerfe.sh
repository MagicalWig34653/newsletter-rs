#!/usr/bin/env bash
# Bilder zu „Entwürfe“ und „Versände“ nach docs/bilder/entwuerfe/ (hell/dunkel, Rechner 1280×800 und Handy 390×844):
# leere Listen, Listen, Entwurf mit Vorschau daneben bzw. hinter dem Umschalter, Bericht, Zustand nach der Freigabe.
# Eigene MariaDB und eigenes Mailpit (nur Beispieldaten unter example.test), Aufräumen nur dieser Container.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/entwuerfe}
bilder_rahmen newsletter-rs-bilder-entw

# Wie ein echter Mailserver: Adressen unter alt.example.test gibt es nicht (Fehlschläge im Bericht).
bilder_dienste --smtp-allowed-recipients '^[^@]+@example\.test$'
# Grenzen klein: der erste Versand passt hinein, der zweite bleibt mitten im Lauf stehen („läuft“).
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" \
  NEWSLETTER_SEND_PER_MINUTE=12 NEWSLETTER_SEND_PER_HOUR=8 NEWSLETTER_SEND_PER_DAY=500
VERWALTER_LINK=$(verwalter_link chef@example.test)
echo "Bilder nach $OUT (Teil 1) …"
BILDER_TEIL=1 STATE=$TMP/sitzung.json BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK DB_CONTAINER=$DB_NAME \
  node "$ROOT/scripts/bilder-entwuerfe.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
# Teil 2: dieselbe Datenbank, aber ohne kleine Grenzen. Die Versände nach der Freigabe laufen durch, und jede Darstellung
# bekommt einen eigenen Newsletter mit eigenem Betreff (kein Satz gleicher, scheinbar hängender Versände).
app_stopp
# Die Grenzen stehen nach dem ersten Start beim Mailserver in der Datenbank (die Umgebung gilt nur einmal).
docker exec "$DB_NAME" mariadb -uroot -p"$DB_ROOT_PW" bilder -e "UPDATE mailserver SET pro_minute = 500, pro_stunde = 500, pro_tag = 5000" >/dev/null
app_start "$ROOT/target/debug/newsletter" "$TMP/app2.log"
echo "Bilder nach $OUT (Teil 2) …"
BILDER_TEIL=2 STATE=$TMP/sitzung.json BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT DB_CONTAINER=$DB_NAME \
  node "$ROOT/scripts/bilder-entwuerfe.mjs" || { tail -40 "$TMP/app2.log"; exit 1; }
echo "fertig."

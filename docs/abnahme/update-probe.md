# Update-Probe: vom ältesten unterstützten Stand v0.12.0 und zurück (Karte 6126F783)

`make update-probe` (`scripts/update-probe.sh compose|swarm`): Installation mit den Betriebsdateien von **v0.12.0**
und dem veröffentlichten Abbild `newsletter-rs:sha-f232ead` (der Tag `sha-<kurz>` des Release-Tags; mit `ALT_REF` und
`ALT_ABBILD` lässt sich ein anderer Stand wählen). Der alte Stand legt den Mailserver beim ersten Start aus `SMTP_*`
an (STARTTLS, Benutzer, verschlüsseltes Passwort), dazu kommen Altdaten (3 angemeldete Empfänger, 1 abgemeldeter,
1 bereinigter, 1 unbestätigter, 1 fertiger Versand, 1 Versand an der Tagesgrenze, 1 Entwurf). Dann Update auf den
aktuellen Baum, Rückweg auf das alte Abbild mit migrierter Datenbank, erneutes Update. Nur Mailpit und `example.test`.

Geprüft wird, dass nichts verloren geht:

- Empfänger, Versandstand und Prüfzahlen (Abos, Tokens, alte Links) sind nach Update und Rückweg unverändert.
- Der Mailserver samt verschlüsseltem Passwort steht byte-genau wie vorher in der Datenbank; die Freigabe für Mailserver
  im eigenen Netz (Einstellung der Verwaltung) bleibt.
- Die alten `SMTP_*`-Zeilen in der `.env` (und unter Swarm das Secret `smtp_pass`) werden nicht mehr gelesen und nicht
  mehr an die App gereicht; das Aufräumen laut Anleitung (`settings.sh --unset`, `docker secret rm`) geht ohne Fehler.
- Der Rückweg auf v0.12.0 läuft (die Befehle `campaign`/`benutzer`/`import` lehnen die neuere Datenbank ab, der Server
  läuft); eine dort angelegte Person und ein dort geschriebener Versand sind nach dem erneuten Update vollständig da.

Ältere Installationen als v0.12.0 gehen zuerst auf v0.16.0; dort läuft die Übernahme alter `.env`-Werte. Dieser Pfad
wird nicht mehr geprüft (seit der Entfernung der Übergangspfade, Karte 6126F783: keine Übernahme von `SMTP_*` & Co., kein
Umstellen von `<STACK>_database_url`, kein Wächter-Dienst).

## Protokoll

Der Lauf gegen den aufgeräumten Baum steht noch aus: `make update-probe` (baut das Abbild, dann Compose und Swarm) und
das Ergebnis hier einfügen.

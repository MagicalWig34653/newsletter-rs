# Entscheidungen

Kurze Einträge: Datum, Entscheidung, Grund. Neue Einträge unten anfügen.

## 2026-12-04 – Erster Versand: Fotos nur als Link

Entscheidung (Lino, 07:11): Für den ersten Versand reichen Fotos als `https://`-Link im HTML; Fotos aus dem
Chat kommen in Stufe 2.
Grund: Der erste Versand (Mo 7.12.) sollte nicht an einer neuen Ablage hängen.

## 2026-12-04 – Stufe 2: Fotos aus dem Chat über den Download-Link des Anhangs

Entscheidung: Neues Werkzeug `foto_uebernehmen` (Recht `assistent.versenden`). Der Assistent gibt den
Download-Link des Fotos aus dem Chat weiter (z. B. den kurzlebigen Link eines Chat-Anhangs) und eine kurze
Beschreibung als Alternativtext. Das Programm lädt das Foto selbst und liefert ein fertiges `<img>` für
`entwurf_speichern`.
Grund: Ein Assistent kann die Bytes eines Chat-Bildes nicht verlässlich als Werkzeug-Argument weitergeben
(ein Handyfoto wären Millionen Zeichen Base64); einen Download-Link geben Chat-Plattformen für Anhänge her.

## 2026-12-04 – Stufe 2: Quellen, Ablage, Größe, Löschfrist

- **Nur eingetragene Quellen:** `NEWSLETTER_FOTO_QUELLEN` (Ursprünge, durch Komma getrennt); ohne Eintrag
  ist die Übernahme aus. Keine Umleitungen, 20 s Zeitlimit, höchstens 15 MB. Grund: Das Programm ruft
  sonst beliebige Adressen ab (auch interne Dienste im Servernetz).
- **Ablage in der Datenbank** (Tabelle `fotos`), öffentlich unter `/fotos/<zufall>.jpg`. Grund: kein
  zusätzliches Volume im Einsatz, die Fotos sind in der Datensicherung der Datenbank enthalten; ein
  Foto ist nach dem Verkleinern meist 100–300 KB groß.
- **Größe/Format:** Exif-Drehung angewendet, auf 1200 Pixel Breite verkleinert (600 Pixel in der Mail,
  doppelt für scharfe Bildschirme), als JPEG (Qualität 82) neu gespeichert. Angenommen werden JPEG, PNG und
  WebP; HEIC nicht (die Meldung sagt, was zu tun ist). Grund: Mail-Programme zeigen JPEG überall; das neue
  Speichern entfernt Exif-Daten wie Aufnahmeort und Gerät.
- **Löschfrist:** Fotos, die in keinem Newsletter vorkommen, löscht das Programm nach 7 Tagen (bei jedem
  neuen Foto und stündlich). Fotos in Newslettern bleiben, solange der Newsletter da ist. Grund: Mail-Programme
  laden Bilder beim Öffnen, auch Wochen nach dem Versand.
- **Alternativtext ist Pflicht** (`beschreibung`, höchstens 300 Zeichen). Grund: Barrierefreiheit und
  Anzeige, wenn ein Mail-Programm Bilder blockiert.

## 2026-12-04 – Anmeldung nur per Passkey (Karte 37B8D811)

- **Nur Passkey** (WebAuthn) für Verwaltung und OAuth-Anmeldung des Assistenten (`/mcp`); Passwort-Anmeldung,
  `/verwaltung/passwort` und Argon2 sind entfernt. Grund: Auftrag; gleiche Bauart wie Todolino, thermoctl und
  form-backend. Ohne Passwort gibt es nichts, was sich erraten, wiederverwenden oder abfischen lässt.
- **Erster Verwalter** über `newsletter benutzer anlegen`, das einen einmaligen Einrichtungslink (60 Minuten)
  ausgibt; weitere Personen per Einladung (48 Stunden). Grund: kein Standardzugang; Eingeladene öffnen die
  Einladung oft nicht sofort.
- **Mehrere Passkeys** je Konto, der letzte lässt sich nicht entfernen (`409`). Grund: sonst sperrt man sich mit
  einem Klick aus.
- **Neuer Passkey** über einen Link per Mail (einmal): selbst angefordert über „Kein Passkey zur Hand?“
  (60 Minuten, Antwort immer gleich) oder von einem Verwalter geschickt (48 Stunden wie eine Einladung); das
  Einlösen beendet alle Sitzungen.
  Grund: ersetzt den Passwort-Reset mit gleicher Sicherheit (Zugriff aufs Postfach); ohne ihn wäre ein
  verlorenes Handy beim einzigen Verwalter ein Server-Eingriff.
- **Prüfung im Programm** (ES256 mit `p256`, CBOR mit `ciborium`) statt `webauthn-rs`. Grund: `webauthn-rs`
  braucht OpenSSL und bricht den Multi-Arch-Build; der Umfang (nur ES256, ohne Attestierung) ist klein und
  vollständig getestet.
- **Regeln:** auffindbare Schlüssel und Benutzerprüfung Pflicht, keine Attestierung; Challenge 5 Minuten,
  einmal, an Zweck und Person bzw. Link gebunden; zurückfallender Zähler wird abgelehnt; nach außen gleiche
  Antwort für jeden Fehler, der Grund steht nur im Log. Grund: übliche Mindestanforderungen; die gleiche
  Antwort verrät nicht, ob es eine Adresse oder einen Schlüssel gibt.
- **Domain und Ursprung** kommen aus `NEWSLETTER_PUBLIC_URL` (überschreibbar mit `NEWSLETTER_PASSKEY_RP_ID` und
  `NEWSLETTER_PASSKEY_ORIGIN`). Ohne `https://` und Namen (außer `localhost`) sind Passkeys aus, das Programm
  warnt beim Start. Grund: Browser lassen Passkeys nur so zu; Tests laufen deshalb unter `http://localhost`.

## 2026-12-05 – Gesamtprobe als wiederholbares Skript mit Docker Compose

Entscheidung: `make gesamtprobe` (`scripts/gesamtprobe.sh` + `.mjs`) spielt den Ablauf der Deploy-Anleitung gegen den
Beispiel-Stack aus `deploy/compose.beispiel.yml` durch (Verwalter mit Passkey, Assistent per OAuth, Import, Website,
Versand in Portionen) und schreibt Bilder und Mitschnitt; Protokoll in `docs/gesamtprobe-stufe1.md`.
Grund: Eine einmalige Handprobe ließe sich vor dem Mo 7.12. und nach Änderungen nicht wiederholen; das Skript prüft
den echten Compose-Stack mit dem gebauten Abbild, den die bestehenden E2E-Tests (Programm als Prozess) nicht abdecken.
Es ersetzt `make e2e` nicht und läuft nicht in der CI (baut ein Abbild, braucht Docker Compose und etwa 3 Minuten).

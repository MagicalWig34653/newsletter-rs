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

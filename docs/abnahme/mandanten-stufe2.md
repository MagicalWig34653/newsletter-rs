# Abnahme Mandanten Stufe 2 (Karte 6C8D35D0, PR #25) – Inventar

Stand 7.12. abends (nach der Nachforderung): `make test` 232 Tests grün, `make e2e` 44 Rust-E2E und beide Browserläufe grün (Programm als Prozess
gegen MariaDB und Mailpit). Alle Bilder aus der echten App mit Testdaten (`make bilder-mandanten`), jedes in vier
Fassungen: `<name>-hell`, `-dunkel`, `-hell-handy`, `-dunkel-handy` in `docs/bilder/mandanten/`.

| # | Kriterium (Kartentext) | Bild (`docs/bilder/mandanten/`) | Test |
|---|---|---|---|
| 1 | Kunden anlegen und umbenennen | `kunden`, `dialog-neuer-kunde`, `dialog-umbenennen`, `fehler-name-vergeben`, `kunde-angelegt`, `kunde-neu-leer` | `e2e/verwaltung.mjs` „Mehrere Kunden“; `mandanten::superadmin_legt_kunden_an_benennt_um_und_andere_duerfen_das_nicht` |
| 2 | Verwalter je Kunde einladen | `personen`, `dialog-einladen` (nennt den Kunden), `verwalter-je-kunde` (markiert: kein Umschalter, kein Menüpunkt „Kunden“) | `e2e/verwaltung.mjs` „Verwalter nur für diesen Kunden einladen“; `mandanten::verwalter_je_kunde_einladen` |
| 3 | Umschalter, Daten getrennt | `umschalter` (markiert), `nach-wechsel` (Handy: Kunde in der Kopfleiste), `empfaenger-erster-kunde`, `empfaenger-zweiter-kunde` | `e2e/verwaltung.mjs` (Umschalter, fremde Empfänger unsichtbar); `mandanten::daten_der_kunden_sind_getrennt`, `versand_nur_an_empfaenger_des_kunden_mit_dessen_absender_und_links` |
| 4 | Website-Schlüssel und Turnstile je Kunde | `website-anbindung` (markiert; Werte werden nie zurückgegeben) | `e2e::z_zwei_kunden_website_versand_assistent_und_schluesselwechsel`; `mandanten::anmeldeseite_texte_farbe_und_website_schluessel_je_kunde` |
| 5 | Texte und Akzentfarbe je Kunde | `einstellungen` (Farbfeld, Hilfe zu „Thema“), `fehler-farbe`, `anmeldeseite` (grün), `anmeldeseite-erster-kunde` (blau, Vorgabetexte) | `e2e/verwaltung.mjs` „Farbe, Texte“ (Knopffarbe geprüft, Hinweisfelder bei 390 px) |
| 6 | Anmeldeseite je Kunde | `anmeldeseite`, `anmeldeseite-erster-kunde` | `e2e/verwaltung.mjs` „Eigene Anmeldeseite“ (anmelden, bestätigen, abmelden unter `/k/<kennung>/`); `e2e::z_zwei_kunden_…` |
| 7 | Assistent (MCP) je Kunde | ohne Oberfläche | `e2e::z_zwei_kunden_…` (stdio: Entwurf, Test-Mail, Freigabe, Versand nur an diesen Kunden); `mandanten::assistent_arbeitet_je_kunde` (Rechte je Person); `e2e/verwaltung.mjs` (`/mcp` mit OAuth, `kunde`) |
| 8 | Schlüsselwechsel für Mailserver-Passwörter | ohne Oberfläche | `mandanten::schluesselwechsel_verschluesselt_alles_neu` (Passwort und beide Website-Werte); `e2e::z_zwei_kunden_…` (Neustart mit altem und neuem, dann nur neuem Schlüssel) |

Nicht Teil der Karte: Rückläufer über IMAP, eigene Mailserver-Software.

## Vor dem Mergen

- Erst nach dem Versand am 9.12. mergen, nichts ausrollen.
- Rückweg auf das vorige Abbild nur, solange es genau einen Kunden gibt.
- Die Akzentfarbe gilt für die öffentlichen Seiten; die Mails haben wie bisher keine Kundenfarbe.
- Bekannte Grenze (`docs/entscheidungen.md`, 7.12.): Kunden-Verwalter sind Vertrauenspersonen, keine
  Selbstbedienung.

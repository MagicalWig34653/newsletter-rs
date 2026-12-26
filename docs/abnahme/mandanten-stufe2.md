# Acceptance tenants stage 2 (card 6C8D35D0, PR #25) – inventory

As of 7.12. evening (after the follow-up demand): `make test` 232 tests green, `make e2e` 44 Rust E2E and both browser runs green (program as a process
against MariaDB and Mailpit). All images from the real app with test data (`make bilder-mandanten`), each in four
versions: `<name>-hell`, `-dunkel`, `-hell-handy`, `-dunkel-handy` in `docs/bilder/mandanten/`.

| # | Criterion (card text) | Image (`docs/bilder/mandanten/`) | Test |
|---|---|---|---|
| 1 | Create and rename customers | `kunden`, `dialog-neuer-kunde`, `dialog-umbenennen`, `fehler-name-vergeben`, `kunde-angelegt`, `kunde-neu-leer` | `e2e/verwaltung.mjs` „Mehrere Kunden“; `mandanten::superadmin_legt_kunden_an_benennt_um_und_andere_duerfen_das_nicht` |
| 2 | Invite administrators per customer | `personen`, `dialog-einladen` (names the customer), `verwalter-je-kunde` (marked: no switcher, no menu item „Kunden“) | `e2e/verwaltung.mjs` „Verwalter nur für diesen Kunden einladen“; `mandanten::verwalter_je_kunde_einladen` |
| 3 | Switcher, data separated | `umschalter` (marked), `nach-wechsel` (phone: customer in the header bar), `empfaenger-erster-kunde`, `empfaenger-zweiter-kunde` | `e2e/verwaltung.mjs` (switcher, other customers' recipients invisible); `mandanten::daten_der_kunden_sind_getrennt`, `versand_nur_an_empfaenger_des_kunden_mit_dessen_absender_und_links` |
| 4 | Website key and Turnstile per customer | `website-anbindung` (marked; values are never returned) | `e2e::z_zwei_kunden_website_versand_assistent_und_schluesselwechsel`; `mandanten::anmeldeseite_texte_farbe_und_website_schluessel_je_kunde` |
| 5 | Texts and accent colour per customer | `einstellungen` (colour field, help on „Thema“), `fehler-farbe`, `anmeldeseite` (green), `anmeldeseite-erster-kunde` (blue, default texts) | `e2e/verwaltung.mjs` „Farbe, Texte“ (button colour checked, hint fields at 390 px) |
| 6 | Signup page per customer | `anmeldeseite`, `anmeldeseite-erster-kunde` | `e2e/verwaltung.mjs` „Eigene Anmeldeseite“ (sign up, confirm, unsubscribe under `/k/<kennung>/`); `e2e::z_zwei_kunden_…` |
| 7 | Assistant (MCP) per customer | without UI | `e2e::z_zwei_kunden_…` (stdio: draft, test mail, approval, send only to this customer); `mandanten::assistent_arbeitet_je_kunde` (rights per person); `e2e/verwaltung.mjs` (`/mcp` with OAuth, `kunde`) |
| 8 | Key change for mail server passwords | without UI | `mandanten::schluesselwechsel_verschluesselt_alles_neu` (password and both website values); `e2e::z_zwei_kunden_…` (restart with old and new key, then only the new one) |

Not part of the card: bounces via IMAP, own mail server software.

## Before merging

- Merge only after the send on 9.12., roll out nothing.
- Way back to the previous image only as long as there is exactly one customer.
- The accent colour applies to the public pages; the mails have no customer colour, as before.
- Known limit (`docs/entscheidungen.md`, 7.12.): customer administrators are persons of trust, not
  self-service.

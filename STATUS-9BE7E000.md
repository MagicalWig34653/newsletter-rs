# Stand Karte 9BE7E000 (Kunden-Domains), Auftrag f-00fbbcc5

## Erledigt (WIP, Branch brain/9BE7E000-customer-domains)
- Migration 0032: `mandanten.link_mode/link_url/link_checked_at`, Tabelle `customer_hosts` (alte Hosts bleiben gültig).
- `Mandant::basis` = einzige Stelle für Leser-Links (Kunden-Adresse, sonst System-Adresse mit `/k/…`).
- `src/link_address.rs`: Host normalisieren, Zuordnung, Speichern, Prüfung (HMAC-Antwort unter
  `/.well-known/newsletter-link-check`), Testhaken `NEWSLETTER_LINK_CHECK_LOCAL` (nur E2E-Bau).
- `src/host_routing.rs`: Middleware vor dem Routing; Kunden-Host → nur öffentliche Seiten (umgeschrieben auf
  `/k/<kennung>`), fremde Tokens 404, unbekannter Host 404 (sobald eine Adresse existiert), /health /ready offen.
- Verwaltung: `POST /verwaltung/api/link-address` (Prüfen und speichern, mode system|subdomain),
  `/link-address/remove`; `einstellungen` liefert `link_address`.
- MCP: `kunden` nennt Adresse, neu `customer_link_check`.
- Frontend: Kunde aus `<meta name="newsletter-customer">` auf Kunden-Host.
- E2E `kd_two_customers_with_own_addresses` (tests/e2e_teile/customer_domains.rs) grün.

## Offen (Nachtrag Lino 16:50: Standard je Kunde + Überschreibung je Formular)
1. ERLEDIGT Backend: Überschreibung je Formular (`optin_ways.link_host`, `POST /verwaltung/api/ways/{id}/link-address`), E2E grün. Offen dazu: Feld im Formular-Dialog.
   Formulars, sonst Kunden-Standard; Abmeldelinks immer Kunden-Standard. E2E: Formular mit eigener Adresse +
   Formular mit Standard.
2. ERLEDIGT Oberfläche: Karte „Adresse in E-Mails“ (LinkAddressCard.svelte in Einstellungen), Feld im Formular-Dialog (Forms.svelte). Bilder: docs/bilder/kundendomain/ (make bilder-kundendomain).
3. Fotos beim Versand auf Kunden-Adresse umschreiben.
4. Doku/Proxy-Anleitung, entscheidungen.md-Eintrag, `make test`, PR, Merge, Release-Image.
5. Danach Weg A (SDK).

## Nächster Schritt
Punkt 1 (Formular-Überschreibung) im Backend, dann Oberfläche.

## Lokal testen
`source /tmp/kd-env.sh` (PATH mit rustup-Toolchain, Container newsletter-rs-kd-*), dann
`cargo test --features e2e --test e2e kd_`.

## Stand 17:55 (nach Merge von #105 = d26f67e)
- Weg B + Formular-Überschreibung gemergt (#105, d26f67e), CI grün; Image-Lauf 50338955004 auf main.
- Weg A auf Branch brain/9BE7E000-way-a: Schritt 1 Links `newsletter.php?aktion=…` und Schritt 2 `POST /api/website/link` (E2E kd_way_a_… grün), Schritt 3 SDK `Newsletter\LinkPage` + `sdk/php/examples/newsletter.php` (E2E kd_way_a_links_… mit php -S grün) erledigt. Schritt 4 Modus website in Verwaltung mit Prüfung (E2E grün). Schritt 5 Schlüsseldatei erzeugen (E2E grün). Schritt 6 UI Weg A (Karte, Schlüsseldatei-Download). Offen: Bilder Weg A, Fotos über die Seite, Paket-Download, make test, PR.
- Nächste Schritte Weg A: POST /api/website/link (signiert, website_tor), SDK `Newsletter\Seite` + Beispiel
  newsletter.php, Modus `website` in link-address (Prüfung `?aktion=pruefen&c=`), Schlüsseldatei erzeugen, UI, E2E mit php -S.

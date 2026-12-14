# Probelauf fester Stand v0.5.0 (14.12.2026)

Stand: `7b844e1` (= Tag `v0.5.0`). Befehl: `scripts/e2e.sh` (eigene Container, MariaDB und Mailpit, nie echte Adressen).
Ergebnis: Rust-E2E 56 ok, 0 fehlgeschlagen; Browser-E2E, Verwaltung im Browser sowie Entwürfe und Versände grün.

Abgedeckter Weg (Testname → Schritt):

| Schritt | Test |
|---|---|
| Import (Trockenlauf, Lauf, Wiederholung) und Versand | `l_import_aus_mailchimp_trockenlauf_lauf_wiederholung_und_versand` |
| Entwurf, Test-Mail, Freigabe, Bericht (Assistent) | `p_assistent_entwurf_test_mail_freigabe_und_bericht` |
| Test-Mail nur an eine Adresse | `k_test_mail_nur_an_eine_adresse` |
| Versand an alle Bestätigten | `g_versand_an_alle_bestaetigten` |
| Willkommensmail, Kopfzeilen, Ein-Klick-Abmeldung | `b_willkommensmail_mit_kopfzeilen_und_ein_klick_abmeldung` |
| Abmeldung über die Seite, neuer Abmeldelink | `c_abmeldung_ueber_die_seite`, `e_neuer_abmeldelink_per_mail` |
| Zwei Kunden, Versand, Schlüsselwechsel | `z_zwei_kunden_website_versand_assistent_und_schluesselwechsel` |
| Entwurf → Test-Mail → Freigabe → Versand im Browser | `e2e/entwuerfe.mjs` |

Image: CI-Lauf auf dem Tag, je Plattform Smoke und Swarm-Smoke (Erstinstallation, Update, Rückweg mit `update.sh`),
dann Push an `ghcr.io/magicalwig34653/newsletter-rs` und Manifest-Prüfung (beide Plattformen).

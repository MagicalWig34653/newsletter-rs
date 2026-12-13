# Abnahme: Rückfrage vor jeder Mail aus der Verwaltung (Karte C7D02F07, PR #51)

Alle Bilder aus der echten App mit Testdaten (`make bilder-verwaltung`), je in vier Fassungen: `<name>-hell`, `-dunkel`,
`-hell-handy` (390 px), `-dunkel-handy` in `docs/bilder/verwaltung/`. Adressen nur unter `example.test`.

## Bilder

| Bild | Hier prüfen |
|---|---|
| `mail-rueckfrage-einladung` | Die Überschrift nennt die Adresse, der Rahmen zeigt An, Betreff, Absender und wie lange der Link gilt. Zwei Knöpfe: „Einladen und E-Mail senden“ und „Zurück“. Noch ist nichts angelegt. |
| `mail-rueckfrage-einladung-konto` | Gleiche Anordnung bei einer Adresse mit vorhandenem Konto: der markierte Hinweis sagt „nur ein Hinweis, kein neuer Link“; keine Gültigkeitszeile. |
| `mail-rueckfrage-link` | Gleiche Anordnung vor „Einladung erneut schicken“ (neuer Einrichtungslink an eine bestehende Person). |
| `mail-rueckfrage-testmail` | Gleiche Anordnung vor der Test-Mail eines Entwurfs: Betreff mit „[Test]“, Hinweis, dass an Empfänger nichts geht. |
| `versand-getestet`, `versand-entwurf`, `versand-code-falsch` | Der Knopf zur Freigabe nennt die Zahl: „An 16 Empfänger freigeben und versenden“ (dort steht keine zweite Rückfrage davor; die Code-Frage bleibt die Bestätigung). |

## Alle Aktionen, die eine Mail auslösen

| # | Aktion in der Oberfläche | Frage | Test (Rust) |
|---|---|---|---|
| 1 | Benutzer einladen | ja | `verwaltung::einladen_fragt_erst_zurueck_und_schickt_nach_ja_genau_eine_mail` |
| 2 | Link schicken / Einladung erneut | ja | `verwaltung::link_schicken_fragt_erst_zurueck` |
| 3 | Anmelde-Adresse ändern (Konto) | ja, nennt den Hinweis an die alte Adresse | `verwaltung::anmelde_adresse_aendern_fragt_erst_zurueck` |
| 4 | Empfänger hinzufügen / Bestätigung erneut | ja | `verwaltung::empfaenger_hinzufuegen_fragt_erst_zurueck` |
| 5 | Empfänger-Adresse ändern | ja | `verwaltung::empfaenger_adresse_aendern_fragt_erst_zurueck` |
| 6 | Test-Mail zum Newsletter | ja | `verwaltung::test_mail_zum_newsletter_fragt_erst_zurueck` |
| 7 | Test-Mail eines Mailservers | ja | `verwaltung::test_mail_des_mailservers_fragt_erst_zurueck` |
| – | Versand freigeben | eigene Code-Frage, Knopf nennt die Empfängerzahl | bestehende Versandtests, `e2e/verwaltung.mjs` |
| – | Versand fortsetzen | keine (schon freigegeben) | – |
| – | Import | schickt keine Mails | – |

Nicht betroffen (keine Aktion in der Verwaltung): Anmeldung auf der Website, Abmelde-Link, Kontosperre, Versandbericht,
der selbst angeforderte Link auf der Anmeldeseite.

Echtes E2E mit Mailpit: `e2e::mail_rueckfrage_vor_jeder_aktion_mit_echtem_postausgang` (alle sieben Aktionen: erst 428 und
kein Postausgang, dann genau eine Mail, auch bei doppelt gesendeter Anfrage). Browser: Block „Rückfrage vor der Mail“ in
`e2e/verwaltung.mjs` (Dialog, „Zurück“ behält die Eingaben, Doppelklick gibt eine Mail und eine Person).

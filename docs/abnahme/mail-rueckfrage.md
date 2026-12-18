# Abnahme: Rückfrage vor jeder Mail aus der Verwaltung (Karte C7D02F07, PR #51)

Alle Bilder aus der echten App mit Testdaten (`make bilder-verwaltung`), je in vier Fassungen: `<name>-hell`, `-dunkel`,
`-hell-handy` (390 px), `-dunkel-handy` in `docs/bilder/verwaltung/`. Adressen nur unter `example.test`.

## Bilder

| Bild | Hier prüfen |
|---|---|
| `mail-rueckfrage-einladung` | Die Überschrift nennt die Adresse, der Rahmen zeigt An, Betreff, Absender und wie lange der Link gilt. Zwei Knöpfe: „Einladen und E-Mail senden“ und „Zurück“. Noch ist nichts angelegt. |
| `einladung-erfolg` | Nach „Einladen und E-Mail senden“: die rot umrandete grüne Meldung sagt, dass die Person angelegt ist und einen Link für Passwort oder Passkey bekommt; darunter steht sie mit „Einladung offen“ in der Liste. |
| `mail-rueckfrage-einladung-konto` | Die Adresse hat schon ein Konto bei einem **anderen** Kunden (sichtbar nur für die, die alle Kunden verwalten): der markierte Hinweis sagt „nur ein Hinweis, kein neuer Link“; keine Gültigkeitszeile. |
| `mail-rueckfrage-einladung-schon-da` | Die Person gehört schon zu diesem Kunden: **keine Rückfrage**, gleich die rote Meldung „Diese Adresse hat schon einen Zugang.“ im Einladen-Dialog, es geht keine Mail raus. |
| `mail-rueckfrage-link` | Gleiche Anordnung vor „Link schicken“ (neuer Einrichtungslink an eine bestehende Person). |
| `mail-rueckfrage-anmeldeadresse` | Eigene Anmelde-Adresse im Konto: Hinweis nennt, dass bis zum Klick die bisherige Adresse gilt und dorthin später ein Hinweis geht; Link gilt 60 Minuten. |
| `mail-rueckfrage-empfaenger-neu` | Empfänger hinzufügen, neue Adresse: Hinweis „Newsletter gehen erst nach der Bestätigung an die Adresse“, kein Widerspruch. (Ist die Adresse schon bestätigt, geht keine Mail raus und es erscheint keine Rückfrage.) |
| `mail-rueckfrage-empfaenger-offen` | Empfänger hinzufügen, Adresse steht schon in der Liste, ist aber nie bestätigt und die letzte Mail ist mehr als 15 Minuten her: Hinweis „noch nicht bestätigt“, es geht eine neue Bestätigungs-Mail raus. |
| `mail-rueckfrage-empfaenger-abgemeldet` | Empfänger hinzufügen, die Adresse hat sich **abgemeldet**: Hinweis „Diese Adresse hat sich abgemeldet. Die Bestätigungs-Mail lädt sie ein, sich wieder anzumelden …“ (nicht „noch nicht bestätigt“). |
| `mail-rueckfrage-empfaenger-bereinigt` | Empfänger hinzufügen, die Adresse wurde **bereinigt** (Mails kamen früher nicht an): Hinweis „… sie wurde bereinigt. Die Bestätigungs-Mail versucht es noch einmal …“. |
| `mail-rueckfrage-empfaenger-sperrfrist` | Empfänger hinzufügen, die Adresse hat vor wenigen Sekunden eine Bestätigungs-Mail bekommen: **keine Rückfrage**, gleich die grüne Meldung „… steht schon in der Liste. Es geht keine weitere Bestätigungs-Mail raus: Zwischen zwei Mails liegen mindestens 15 Minuten, und je Adresse gehen höchstens 5 in 24 Stunden.“ (so stimmt der Text auch bei der Tagesgrenze). |
| `mail-rueckfrage-adresse-wechsel` | Adresse eines angemeldeten Empfängers ändern: Hinweis „Bis zur Bestätigung geht der Newsletter weiter an <alte Adresse>“. |
| `mail-rueckfrage-adresse-ersetzen` | Adresse eines nie bestätigten Empfängers ändern: Hinweis „<alte Adresse> wurde nie bestätigt und wird sofort ersetzt“ (so verhält sich das Formular tatsächlich). |
| `mail-rueckfrage-mailserver` | Test-Mail eines Mailservers: Betreff „Test-Mail über …“, an die eigene Adresse. |
| `mail-rueckfrage-testmail` | Gleiche Anordnung vor der Test-Mail eines Entwurfs: Betreff mit „[Test]“, Hinweis, dass an Empfänger nichts geht. |
| `versand-getestet`, `versand-entwurf`, `versand-code-falsch` | Der Knopf zur Freigabe nennt die Zahl: „An 16 Empfänger freigeben und versenden“ (dort steht keine zweite Rückfrage davor; die Code-Frage bleibt die Bestätigung). |

## Alle Aktionen, die eine Mail auslösen

| # | Aktion in der Oberfläche | Frage | Test (Rust) |
|---|---|---|---|
| 1 | Benutzer einladen | ja; keine Frage, wo die Einladung scheitert (schon bei diesem Kunden, gesperrt, fremdes Konto ohne Recht) | `verwaltung::einladen_fragt_erst_zurueck_und_schickt_nach_ja_genau_eine_mail`, `…::einladen_ohne_mail_fragt_nicht_und_nennt_den_grund`, `mandanten::einladen_bestehendes_konto_nennt_nur_den_hinweis` |
| 2 | Link schicken / Einladung erneut | ja | `verwaltung::link_schicken_fragt_erst_zurueck` |
| 3 | Anmelde-Adresse ändern (Konto) | ja, nennt den Hinweis an die alte Adresse | `verwaltung::anmelde_adresse_aendern_fragt_erst_zurueck`, `…::anmelde_adresse_die_eigene_fragt_nicht_und_sagt_es_gleich` (die eigene Adresse: keine Frage) |
| 4 | Empfänger hinzufügen / Bestätigung erneut | ja, nur wenn wirklich eine Mail rausgeht; Text je Status (neu, noch nicht bestätigt, abgemeldet, bereinigt). Keine Frage, wenn die Adresse schon bestätigt ist oder die letzte Bestätigungs-Mail keine 15 Minuten her ist (höchstens 5 je 24 Stunden): dann antwortet der Server gleich mit dem Grund | `verwaltung::empfaenger_hinzufuegen_fragt_erst_zurueck`, `…_frage_passt_zum_fall`, `…_abgemeldet_nennt_die_abmeldung`, `…_bereinigt_nennt_die_bereinigung`, `…_in_der_sperrfrist_fragt_nicht_und_sagt_warum` |
| 5 | Empfänger-Adresse ändern | ja; Text je Fall (angemeldet: alte gilt weiter, nie bestätigt: sofort ersetzt). „Neue Adresse verwerfen“ schickt keine Mail und fragt nicht | `verwaltung::empfaenger_adresse_aendern_fragt_erst_zurueck`, `…::adresse_aendern_frage_nennt_den_wahren_fall`, `…::neue_adresse_verwerfen_geht_ohne_rueckfrage_und_ohne_mail` |
| 6 | Test-Mail zum Newsletter | ja | `verwaltung::test_mail_zum_newsletter_fragt_erst_zurueck` |
| 7 | Test-Mail eines Mailservers | ja | `verwaltung::test_mail_des_mailservers_fragt_erst_zurueck` |
| – | Versand freigeben | eigene Code-Frage, Knopf nennt die Empfängerzahl | bestehende Versandtests, `e2e/verwaltung.mjs` |
| – | Versand fortsetzen | keine (schon freigegeben) | – |
| – | Import | schickt keine Mails | – |

Nicht betroffen (keine Aktion in der Verwaltung): Anmeldung auf der Website, Abmelde-Link, Kontosperre, Versandbericht,
der selbst angeforderte Link auf der Anmeldeseite („Passwort vergessen“), dazu seit der Anmeldung mit Passwort
(Karte CE6D8F74) der Anmelde-Code auf einem neuen Gerät und der Hinweis „neues Gerät“.

Echtes E2E mit Mailpit: `e2e::mail_rueckfrage_vor_jeder_aktion_mit_echtem_postausgang` (alle sieben Aktionen: erst 428 und
kein Postausgang, dann genau eine Mail, auch bei doppelt gesendeter Anfrage). Browser: Block „Rückfrage vor der Mail“ in
`e2e/verwaltung.mjs` (Dialog, „Zurück“ behält die Eingaben, Doppelklick gibt eine Mail und eine Person).

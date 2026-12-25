# Acceptance: confirmation prompt before every mail from the administration (card C7D02F07, PR #51)

All images from the real app with test data (`make bilder-verwaltung`), each in four versions: `<name>-hell`, `-dunkel`,
`-hell-handy` (390 px), `-dunkel-handy` in `docs/bilder/verwaltung/`. Addresses only under `example.test`.

## Images

| Image | Check here |
|---|---|
| `mail-rueckfrage-einladung` | The heading names the address, the frame shows recipient, subject, sender and how long the link is valid. Two buttons: „Einladen und E-Mail senden“ and „Zurück“. Nothing is created yet. |
| `einladung-erfolg` | After „Einladen und E-Mail senden“: the red-framed green message says that the person has been created and gets a link for password or passkey; below, they appear in the list with „Einladung offen“. |
| `mail-rueckfrage-einladung-konto` | The address already has an account at **another** customer (visible only to those who administer all customers): the marked note says „nur ein Hinweis, kein neuer Link“; no validity line. |
| `mail-rueckfrage-einladung-schon-da` | The person already belongs to this customer: **no confirmation prompt**, immediately the red message „Diese Adresse hat schon einen Zugang.“ in the invite dialog, no mail goes out. |
| `mail-rueckfrage-link` | Same arrangement before „Link schicken“ (new setup link to an existing person). |
| `mail-rueckfrage-anmeldeadresse` | Own login address in the account: the note says that until the click the previous address applies and a notice is later sent there; the link is valid for 60 minutes. |
| `mail-rueckfrage-empfaenger-neu` | Add recipient, new address: note „Newsletter gehen erst nach der Bestätigung an die Adresse“, no contradiction. (If the address is already confirmed, no mail goes out and no prompt appears.) |
| `mail-rueckfrage-empfaenger-offen` | Add recipient, the address is already in the list but was never confirmed and the last mail is more than 15 minutes ago: note „noch nicht bestätigt“, a new confirmation mail goes out. |
| `mail-rueckfrage-empfaenger-abgemeldet` | Add recipient, the address has **unsubscribed**: note „Diese Adresse hat sich abgemeldet. Die Bestätigungs-Mail lädt sie ein, sich wieder anzumelden …“ (not „noch nicht bestätigt“). |
| `mail-rueckfrage-empfaenger-bereinigt` | Add recipient, the address was **cleaned** (mails did not arrive before): note „… sie wurde bereinigt. Die Bestätigungs-Mail versucht es noch einmal …“. |
| `mail-rueckfrage-empfaenger-sperrfrist` | Add recipient, the address got a confirmation mail a few seconds ago: **no prompt**, immediately the green message „… steht schon in der Liste. Es geht keine weitere Bestätigungs-Mail raus: Zwischen zwei Mails liegen mindestens 15 Minuten, und je Adresse gehen höchstens 5 in 24 Stunden.“ (this way the text is also right at the daily limit). |
| `mail-rueckfrage-adresse-wechsel` | Change the address of a subscribed recipient: note „Bis zur Bestätigung geht der Newsletter weiter an <alte Adresse>“. |
| `mail-rueckfrage-adresse-ersetzen` | Change the address of a never-confirmed recipient: note „<alte Adresse> wurde nie bestätigt und wird sofort ersetzt“ (this is how the form actually behaves). |
| `mail-rueckfrage-mailserver` | Test mail of a mail server: subject „Test-Mail über …“, to one's own address. |
| `mail-rueckfrage-testmail` | Same arrangement before the test mail of a draft: subject with „[Test]“, note that nothing goes to recipients. |
| `versand-getestet`, `versand-entwurf`, `versand-code-falsch` | The approval button names the number: „An 16 Empfänger freigeben und versenden“ (there is no second prompt before it; the code question remains the confirmation). |

## All actions that trigger a mail

| # | Action in the UI | Prompt | Test (Rust) |
|---|---|---|---|
| 1 | Invite user | yes; no prompt where the invitation fails (already at this customer, locked, another's account without the right) | `verwaltung::einladen_fragt_erst_zurueck_und_schickt_nach_ja_genau_eine_mail`, `…::einladen_ohne_mail_fragt_nicht_und_nennt_den_grund`, `mandanten::einladen_bestehendes_konto_nennt_nur_den_hinweis` |
| 2 | Send link / invitation again | yes | `verwaltung::link_schicken_fragt_erst_zurueck` |
| 3 | Change login address (account) | yes, names the notice to the old address | `verwaltung::anmelde_adresse_aendern_fragt_erst_zurueck`, `…::anmelde_adresse_die_eigene_fragt_nicht_und_sagt_es_gleich` (one's own address: no prompt) |
| 4 | Add recipient / confirmation again | yes, only if a mail really goes out; text per status (new, not yet confirmed, unsubscribed, cleaned). No prompt if the address is already confirmed or the last confirmation mail is less than 15 minutes old (at most 5 per 24 hours): then the server answers immediately with the reason | `verwaltung::empfaenger_hinzufuegen_fragt_erst_zurueck`, `…_frage_passt_zum_fall`, `…_abgemeldet_nennt_die_abmeldung`, `…_bereinigt_nennt_die_bereinigung`, `…_in_der_sperrfrist_fragt_nicht_und_sagt_warum` |
| 5 | Change recipient address | yes; text per case (subscribed: old one stays valid, never confirmed: replaced immediately). „Neue Adresse verwerfen“ sends no mail and does not ask | `verwaltung::empfaenger_adresse_aendern_fragt_erst_zurueck`, `…::adresse_aendern_frage_nennt_den_wahren_fall`, `…::neue_adresse_verwerfen_geht_ohne_rueckfrage_und_ohne_mail` |
| 6 | Test mail for the newsletter | yes | `verwaltung::test_mail_zum_newsletter_fragt_erst_zurueck` |
| 7 | Test mail of a mail server | yes | `verwaltung::test_mail_des_mailservers_fragt_erst_zurueck` |
| – | Approve send | own code question, the button names the number of recipients | existing send tests, `e2e/verwaltung.mjs` |
| – | Resume send | none (already approved) | – |
| – | Import | sends no mails | – |

Not affected (no action in the administration): signup on the website, unsubscribe link, account lock, send report,
the self-requested link on the login page („Passwort vergessen“), and since the login with password
(card CE6D8F74) the login code on a new device and the notice „neues Gerät“.

Real E2E with Mailpit: `e2e::mail_rueckfrage_vor_jeder_aktion_mit_echtem_postausgang` (all seven actions: first 428 and
no outbox, then exactly one mail, also with a request sent twice). Browser: block „Rückfrage vor der Mail“ in
`e2e/verwaltung.mjs` (dialog, „Zurück“ keeps the input, double click gives one mail and one person).

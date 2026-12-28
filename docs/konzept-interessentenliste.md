# Concept: tags and prospect list (card 1214D1B3)

As of main `2302561`. Occasion: readers ask whether there are already tickets for an event. On the website you should be
able to pre-register for it (second double opt-in). The form belongs **to the website and runs via the PHP SDK**;
the newsletter system gets no form page of its own, only the interface. Consent and form texts are
**not** written here (according to Lino they come only tomorrow, on the website). The result is **only a tag on the address**.
Example values here: tag “Kartenverkauf”, identifier `kartenverkauf`.

## 1. Decisions at a glance

| Question | Decision | Reason |
|---|---|---|
| Do pre-registered people get the newsletter? | No. No checkbox “newsletter too”. | Separate consent; the task says “only a tag”. |
| When is a recipient created? | Only on confirmation. Before that only a row in `tag_anmeldungen`. | Open newsletter signups and their tokens stay untouched. |
| Status of new addresses | New status `ohne` (shown as “kein newsletter”) | `pending`/`unsubscribed` would be wrong and would distort numbers. |
| Tags apply | per customer (`mandant_id`) | Recipients are unique per customer. |
| What do website/SDK/MCP name? | the unchangeable `kennung` | Renaming does not break the website. |
| Sending to a tag (shop opening) | Planned, sketch in section 11. Build by 18.12. 09:00 only if time remains after A and B, otherwise a follow-up card. | Lino 17.12.: a second, separate mail when the shop has opened. |
| Where is the form? | Only on the website (PHP SDK). No form page, no public signup endpoint without a signature. | Lino 17.12. 21:12. |
| Where does the consent text come from? | The caller sends version (mandatory) and wording (optional); both are logged. No default text. | Lino 17.12. 21:12. |
| Tags via MCP | read, set **and** create, rename, delete | What the person can do in the administration, the assistant can too. |
| Where are tags managed? | Own page “Tags” (variant A, recommended) instead of a window in “Empfänger” (variant B) | A is visible, has room for mail text and states; B hides the entry. |

## 2. Data model – `migrations/0028_tags.sql` (additions only)

```sql
CREATE TABLE tags (
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,           -- FK mandanten
  kennung VARCHAR(40) NOT NULL,                  -- [a-z0-9-]
  name VARCHAR(100) NOT NULL,
  mail_betreff VARCHAR(200) NULL,                -- confirmation mail; NULL = neutral placeholder
  mail_text VARCHAR(2000) NULL,
  created_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  UNIQUE KEY (mandant_id, kennung), UNIQUE KEY (mandant_id, name));

CREATE TABLE contact_tags (
  contact_id BIGINT UNSIGNED NOT NULL,           -- FK contacts ON DELETE CASCADE
  tag_id BIGINT UNSIGNED NOT NULL,               -- FK tags ON DELETE CASCADE
  seit DATETIME(3) NOT NULL,
  herkunft VARCHAR(16) NOT NULL,                 -- 'formular' | 'verwaltung' | 'assistent'
  PRIMARY KEY (contact_id, tag_id), KEY (tag_id));

CREATE TABLE tag_anmeldungen (                    -- open requests and consent log
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  tag_id BIGINT UNSIGNED NULL,                   -- FK tags ON DELETE SET NULL
  tag_name VARCHAR(100) NOT NULL,
  contact_id BIGINT UNSIGNED NULL,               -- FK contacts ON DELETE CASCADE
  email VARCHAR(254) COLLATE utf8mb4_bin NOT NULL,
  email_norm VARCHAR(254) COLLATE utf8mb4_bin AS (LOWER(email)) STORED,
  offen TINYINT NULL,                            -- 1 until confirmation, then NULL
  token CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NOT NULL UNIQUE,
  einwilligung_version VARCHAR(64) NOT NULL,     -- from the caller
  einwilligung_text VARCHAR(1000) NULL,          -- from the caller, if sent
  quelle VARCHAR(64) NOT NULL,
  signup_at DATETIME(3) NOT NULL, signup_ip VARCHAR(45) NULL,
  expires_at DATETIME(3) NOT NULL,
  confirmed_at DATETIME(3) NULL, confirm_ip VARCHAR(45) NULL,
  widerrufen_at DATETIME(3) NULL,
  UNIQUE KEY (tag_id, email_norm, offen));
```

In addition extend `contacts_status` and `abos_status` by `'ohne'` each (pattern: DROP/ADD CONSTRAINT as for the status
`cleaned`). `abos` must allow `ohne` because the reconciliation mirrors every contact – also in the previous image after
a rollback. `KOPIE` in `src/newsletter.rs` stays unchanged. This way people with rights only on
newsletter 1 also see the pre-registered ones.

**What `ohne` means in the existing code** (one test each):

- Sending: unchanged, only `subscribed`. Pre-registered people never get a newsletter.
- Newsletter signup: normal double opt-in, then `subscribed`, tags stay.
- Administration “Empfänger hinzufügen” and Mailchimp import: treat `ohne` like “not yet signed up” (confirmation mail
  or status from the file), no second row.
- Requesting an unsubscribe link: no mail for `ohne` (there is no subscription).
- Changing the address: rejected with “Diese Adresse ist nur vorgemerkt. Die Person kann sich mit der neuen Adresse selbst vormerken.”
- Unsubscribing from the newsletter removes **no** tags; revoking a pre-registration does **not** change the newsletter status.

## 3. Pre-registration flow (double opt-in)

1. Only `POST /api/website/interesse` (signed, from the PHP SDK): fields like `/api/website/anmelden` plus `tag`,
   `einwilligung_version` (mandatory, 1–64 characters) and `einwilligung_text` (optional, up to 1000). Same checks:
   signature, Turnstile, throttle, honeypot, mail limit; `einwilligung` must be `true`; missing version: 422.
   Unknown tag: 404. A switch per tag is not needed: only someone with the website key gets through.
   `/api/website/anmelden` rejects requests **with** a field `tag` (400), so that a signed pre-registration can never be
   replayed as a newsletter signup.
2. Answer always `{"ergebnis":"danke"}`. No mail **only** if the address has the tag **and** there is
   a confirmed, not revoked row for it. A tag set by hand or by the assistant has no
   proof: then the mail comes, and confirming creates it (`contact_tags.herkunft` becomes `formular`). Otherwise create or
   renew an open row (new token, new version and wording); within the existing minimum interval between two confirmation mails: nothing.
   Along the way delete open rows that expired 30 days ago.
3. Confirmation mail, sender and design of the customer. Only neutral placeholders, adaptable per tag (`mail_betreff`,
   `mail_text`; replacements `{{tag}}`, `{{kunde}}`):
   subject `Bitte bestätigen: {{tag}}`, text `Bitte bestätigen Sie Ihren Eintrag „{{tag}}“. Wenn Sie das nicht waren,
   müssen Sie nichts tun.` Below it the program always appends the links “Bestätigen” and “Austragen”.
4. `/vormerkung/bestaetigen?token=` shows a button (GET changes nothing, `POST /api/interesse/bestaetigen`
   confirms – as for the newsletter). In one transaction: look up the contact by `(mandant_id, email_norm)`, otherwise create it with
   `status='ohne'`, `signup_at/ip`, `source` (double click and parallel cases: `INSERT … ON DUPLICATE KEY UPDATE
   id=id`); **existing contact: no field changes**, not even for `unsubscribed` or `cleaned`. Then
   `contact_tags` (`INSERT … ON DUPLICATE KEY UPDATE herkunft='formular'`), row with `confirmed_at`, `confirm_ip`, `contact_id`, `offen=NULL`,
   `abo_abgleichen`. Second call: success again. Expired: text as in section 6.
5. `/vormerkung/abmelden?token=` (same token, does not expire), button “Austragen”: removes the tag,
   sets `widerrufen_at`. Contact and log stay as proof (as for unsubscribed ones).

All links with `kunde.basis(…)`, so also under `/k/<kennung>/`.

The pages from steps 4 and 5 are not form pages but the targets of the mail links (as for the newsletter).

**Log:** public steps are in `tag_anmeldungen` (version, wording if any, time, IP, source, confirmation, revocation),
visible on the recipient page. Administration and assistant actions (create/change/delete tag, set/remove)
are in `audit_log`. Tags set by hand send no mail and create no proof of consent (origin
visible).

## 4. Rights (no new ones)

| Action | Right |
|---|---|
| Create, rename, delete tags, change mail text | `newsletter.verwalten` (customer right) |
| See tags, filter by tag | `kontakte.lesen` |
| Set/remove tag on a recipient | `kontakte.aendern` (+ `kontakt_gate`) |
| Export | `kontakte.export` |

Numbers and lists always with the `Umfang` filter. Public queries carry `// nl-frei:`; `tests/rechte.rs` gets
the new routes.

## 5. API (contract between both strands)

| Route | Content |
|---|---|
| `GET /verwaltung/api/tags` | `[{id,kennung,name,mail_betreff,mail_text,anzahl}]` |
| `POST /verwaltung/api/tags` | `{name,kennung?}`; identifier otherwise from the name |
| `POST /verwaltung/api/tags/{id}` | `{name,mail_betreff,mail_text}` |
| `POST /verwaltung/api/tags/{id}/loeschen` | – |
| `POST /verwaltung/api/empfaenger/{id}/tags` | `{tag_id,aktiv}` |
| existing: recipient list and `empfaenger.csv` | new parameter `tag=<id>`, status `ohne` (filter value `ohne`); rows with `tags:[{id,name}]` |
| existing: single recipient | plus `tags:[{id,name,seit,herkunft}]`, `vormerkungen:[{tag_name,signup_at,confirmed_at,widerrufen_at,quelle,einwilligung_version,einwilligung_text}]` |
| `POST /api/website/interesse` | section 3 |
| `GET/POST /api/interesse/bestaetigen`, `GET/POST /api/interesse/abmelden` | only the token from the mail; GET answers `{"ok":true,"tag":<Name>}` (the page names the tag) |
| Pages (targets of the mail links) | `/vormerkung/bestaetigen`, `/vormerkung/abmelden`, each also under `/k/{kunde}/…` |

Errors as before `{"fehler": "<deutscher Satz>", "feld"?}`. CSV gets the column `tags` at the end (names with `, `),
with `tag=` additionally `tag_seit`; existing columns stay. Formula protection as before.

## 6. UI (existing design, existing building blocks)

Mockups of all views: section 12. They recreate the real app (`Shell.svelte`, `navigation.ts`, `Empfaenger.svelte`):
bar with icons, customer logo and name at the top, entries Übersicht, Empfänger, **Tags**, Entwürfe, Versände, Import,
below them Verwaltung and at the bottom the person with sign-out. **Place and icon of “Tags”:** group Newsletter, directly below
“Empfänger” (before “Entwürfe”), icon “Tag” (Lucide `Tag`), description in `navigation.ts`, right `kontakte.lesen`.
The recipient table keeps its columns address, status, origin and “Eingetragen am”; only the column “Tags” is new
(between origin and “Eingetragen am”). On the phone the card stays as in the app (address; below it status and, small and grey, “origin · date”); only a row with the tag chips below is new. Status `ohne` has the same name everywhere, **“kein newsletter”** (chip and filter).

Every view: loading (`Laden`/skeleton), error (`Ladefehler` with “Erneut versuchen”), empty, without right; 390 px and
desktop; light and dark. No technical terms such as “Token” or “Slug”.

- **New page “Tags”** (navigation, group Newsletter): “Merkmale an Adressen, zum Beispiel wer sich für den
  Kartenverkauf vorgemerkt hat”. Per tag: name, count (“1 Person” / “3 Personen”, click leads to the filtered list),
  stacked on the phone.
  Empty: “Noch keine Tags. Legen Sie einen an, zum Beispiel „Kartenverkauf“.” Button “Neuer Tag”.
  Dialog: name; “Für die Website” (the `kennung`, read-only, with “Kopieren”: “Damit trägt Ihre Website Personen ein.”);
  subject and text of the confirmation mail (empty = neutral suggestion); “Löschen”, “Abbrechen”, “Speichern”.
  Without `newsletter.verwalten`: list without buttons, sentence “Sie dürfen Tags ansehen, aber nicht ändern.”
  Delete with confirmation prompt: “Tag „X“ bei 3 Personen entfernen und löschen? Die Adressen selbst bleiben. Die Website kann
  danach niemanden mehr dafür eintragen.” Duplicate name: “Diesen Tag gibt es schon.”
- **Recipients:** selection “Tag: alle”, status filter “kein newsletter”, tag chips per row (wrapping), export follows
  the filter. Empty with filter: “Niemand hat diesen Tag.” with “Suche und Filter zurücksetzen”.
- **Single recipient:** card “Tags” (chips with remove, selection “Tag hinzufügen”; without the right read-only; without
  created tags a reference to the page Tags) and “Vormerkungen” (date, confirmed, revoked, wording).
- **Mail link targets** (`App.svelte`, as for the newsletter): button “Bestätigen” or “Austragen”, then “Ihr Eintrag
  ist bestätigt.” or “Sie sind ausgetragen.”; invalid or expired confirm link: “Dieser Link ist nicht mehr gültig. Bitte tragen Sie sich auf der
  Website noch einmal ein.”; invalid withdraw link: “Dieser Link ist nicht mehr gültig. Wenn Sie keine Mails mehr möchten, antworten Sie auf die Mail, die Sie bekommen haben.”
  No form, no consent texts.

## 7. PHP SDK (`sdk/php`)

```php
public function vormerken(string $tag, string $email, bool $einwilligung, string $einwilligungVersion,
    string $turnstile, string $einwilligungText = '', string $quelle = '', string $honeypot = '',
    ?string $leserIp = null): Ergebnis
```

`POST /api/website/interesse`, same key, same signature, same evaluation (200 ok, 422/429/503
result, 400/401/404 `RejectedException`). Shared sending part with `anmelden()` into a private method; its
signature stays. README: call example with visible placeholders (`PLATZHALTER_EINWILLIGUNG`), without worded-out text. Against an old server there is a 404 instead of an
accidental newsletter signup.

## 8. MCP (`src/mcp.rs`)

Permission check as for the existing tools, additionally the recipient rights from section 4 (with `Umfang`).

| Tool | Arguments | Result | Rights |
|---|---|---|---|
| `tags` | – | name, identifier, count | `assistent.lesen`, `kontakte.lesen` |
| `tag_setzen` | `email`, `tag`, `aktiv` | only existing recipients; never creates addresses | `assistent.versenden`, `kontakte.aendern` |
| `tag_speichern` | `tag`? (empty = new), `name`, `mail_betreff`?, `mail_text`? | creates or changes; answer names the name for the website | `assistent.versenden`, `newsletter.verwalten` |
| `tag_loeschen` | `tag`, `bestaetigt` | without `bestaetigt=true` only the confirmation prompt with the count; then delete | `assistent.versenden`, `newsletter.verwalten` |
| `interessenten` | `tag`, `format` = `anzahl`\|`liste`\|`csv`, `seite` | count; list (100 per page); CSV as in the administration | `assistent.lesen`, `kontakte.lesen`; csv: `kontakte.export` |

## 9. Test plan (red first)

- **Rust, MariaDB:** migration; create/rename/delete (log stays); interface (without version 422, version and wording in the log, adaptable mail text); confirming for new, `subscribed`,
  `pending`, `unsubscribed`, `cleaned` (one row per address, status and newsletter token unchanged); double click;
  expired; revocation; minimum interval; cases from section 2; rights and customer separation with counter-check; CSV.
- **E2E (`tests/e2e.rs`, MariaDB + Mailpit):** create tag → pre-register (signed, `/api/website/interesse`) → mail in Mailpit → confirm → filter and
  export → newsletter send does **not** reach the pre-registered address → withdraw. MCP all
  five tools. Tag set by hand + own pre-registration → mail comes, proof is created.
- **SDK:** `client_test.php` (path, body, signature, answers) and `tests/e2e_vormerken.php` against the running
  server with Mailpit, hooked in like `e2e_anmelden.php`.
- **Browser (`e2e/tags.mjs`):** page Tags, filter, single recipient, mail link targets; empty and error;
  390 px and desktop, light and dark; pictures to `docs/bilder/tags/`, looked at.
- **Way back:** `make update-probe` stays green.

## 10. Build split (two strands, no shared file)

**Strand A – server, SDK, MCP** (merge first):
`migrations/0028_tags.sql`, `src/tags.rs` (new: storage and handlers), `src/lib.rs`, `src/store.rs`, `src/web.rs`
(also the new page routes), `src/verwaltung.rs`, `src/website.rs`, `src/mailer.rs`, `src/import.rs`, `src/mcp.rs`,
`sdk/php/**`, `tests/**`, `.github/workflows/**` (if the SDK run needs it).

**Strand B – UI:** `frontend/src/**` (new `verwaltung/seiten/Tags.svelte`; `navigation.ts`, `App.svelte` of the
administration, `Status.svelte`, `Empfaenger.svelte`, `EmpfaengerEinzeln.svelte`, `App.svelte` of the mail link targets, `lib/api.ts`),
`e2e/**`, `scripts/**`, `Makefile`, `docs/bilder/tags/**`.

B builds against the contract in section 5 and accepts the browser tests after the merge of A on its state.

## 11. Later mail for the shop opening (sketch, not part of strands A and B)

**Built on 18.12.2026 (card 03B32A13);** the entry in `docs/entscheidungen.md` is authoritative.

Pre-registered people do not get the main newsletter; according to Lino most are already subscribers anyway and only get
the tag added, their subscription stays unchanged. The shop mail is a **separate send to a tag**:

- **No second newsletter with its own subscriptions**, but a send as before with the recipient group “tag”: later
  `campaigns.tag_id` (NULL = as today). Editor, test mail, approval, throttling and report stay the same.
- **Recipients:** tag set **and** a confirmed, not revoked row in `tag_anmeldungen`, status not
  `cleaned`. Whether the caller's version/wording covers this mail is the website's responsibility. An `unsubscribed` on the main newsletter does not exclude (separate consent).
  Since 20.12. (card 5D74036B) a tag is also a recipient filter: whoever has subscribed to the newsletter and carries the tag
  (import, by hand, self-registered) gets the mail. Without a subscription only one's own registration counts; the
  send page names how many have the tag and get nothing.
- **Withdrawing:** link and one-click header lead to `/vormerkung/abmelden` (token of the registration), not to the
  newsletter unsubscribe. Footer text as an adaptable placeholder.
- **Already needed today and contained in section 2:** `contact_id`, version and wording, confirmation, revocation and permanently
  valid token per registration. No further change to 0028 is needed.
- Until then: CSV export with `tag=`. It also contains tags set by hand, but no revoked pre-registrations; whoever uses it for
  sending in another program loses the withdraw link. Therefore a follow-up card before the shop opening:
  “Versand an einen Tag”.

## 12. Mockups

Drafts in the existing design (not screenshots of the program), example data; source
`docs/konzept/interessentenliste-skizzen.mjs`. The signup form itself is missing on purpose: it belongs to the website.

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Is it clear at a glance what tags are for and how many people each has?</p><img src="bilder/tags-konzept/01-tags-rechner.png" alt="01-tags, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Is it clear at a glance what tags are for and how many people each has?</p><img src="bilder/tags-konzept/01-tags-handy.png" alt="01-tags, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Does one know what to do without an explanation?</p><img src="bilder/tags-konzept/02-tags-leer-rechner.png" alt="02-tags-leer, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Does one know what to do without an explanation?</p><img src="bilder/tags-konzept/02-tags-leer-handy.png" alt="02-tags-leer, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Placeholders in the shape of the list.</p><img src="bilder/tags-konzept/03-tags-laden-rechner.png" alt="03-tags-laden, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Placeholders in the shape of the list.</p><img src="bilder/tags-konzept/03-tags-laden-handy.png" alt="03-tags-laden, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Understandable error with a next step.</p><img src="bilder/tags-konzept/04-tags-fehler-rechner.png" alt="04-tags-fehler, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Understandable error with a next step.</p><img src="bilder/tags-konzept/04-tags-fehler-handy.png" alt="04-tags-fehler, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> View only, without buttons.</p><img src="bilder/tags-konzept/05-tags-ohne-recht-rechner.png" alt="05-tags-ohne-recht, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> View only, without buttons.</p><img src="bilder/tags-konzept/05-tags-ohne-recht-handy.png" alt="05-tags-ohne-recht, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Everything about a tag in one place; the mail text is only a neutral suggestion.</p><img src="bilder/tags-konzept/06-tag-dialog-rechner.png" alt="06-tag-dialog, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Everything about a tag in one place; the mail text is only a neutral suggestion.</p><img src="bilder/tags-konzept/06-tag-dialog-handy.png" alt="06-tag-dialog, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Message directly at the field.</p><img src="bilder/tags-konzept/07-tag-doppelt-rechner.png" alt="07-tag-doppelt, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Message directly at the field.</p><img src="bilder/tags-konzept/07-tag-doppelt-handy.png" alt="07-tag-doppelt, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> The confirmation prompt says what happens and what stays.</p><img src="bilder/tags-konzept/08-tag-loeschen-rechner.png" alt="08-tag-loeschen, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> The confirmation prompt says what happens and what stays.</p><img src="bilder/tags-konzept/08-tag-loeschen-handy.png" alt="08-tag-loeschen, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Filter “Tag” next to status; chips per address.</p><img src="bilder/tags-konzept/09-empfaenger-filter-rechner.png" alt="09-empfaenger-filter, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Filter “Tag” next to status; chips per address.</p><img src="bilder/tags-konzept/09-empfaenger-filter-handy.png" alt="09-empfaenger-filter, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Empty result with a way back.</p><img src="bilder/tags-konzept/10-empfaenger-leer-rechner.png" alt="10-empfaenger-leer, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Empty result with a way back.</p><img src="bilder/tags-konzept/10-empfaenger-leer-handy.png" alt="10-empfaenger-leer, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Change tags and read the proof.</p><img src="bilder/tags-konzept/11-einzeln-rechner.png" alt="11-einzeln, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Change tags and read the proof.</p><img src="bilder/tags-konzept/11-einzeln-handy.png" alt="11-einzeln, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Read only.</p><img src="bilder/tags-konzept/12-einzeln-ohne-recht-rechner.png" alt="12-einzeln-ohne-recht, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Read only.</p><img src="bilder/tags-konzept/12-einzeln-ohne-recht-handy.png" alt="12-einzeln-ohne-recht, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Neutral mail without advertising or consent text.</p><img src="bilder/tags-konzept/13-mail-rechner.png" alt="13-mail, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Neutral mail without advertising or consent text.</p><img src="bilder/tags-konzept/13-mail-handy.png" alt="13-mail, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> One button, no form.</p><img src="bilder/tags-konzept/14-link-bestaetigen-rechner.png" alt="14-link-bestaetigen, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> One button, no form.</p><img src="bilder/tags-konzept/14-link-bestaetigen-handy.png" alt="14-link-bestaetigen, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Success after confirming.</p><img src="bilder/tags-konzept/15-link-bestaetigt-rechner.png" alt="15-link-bestaetigt, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Success after confirming.</p><img src="bilder/tags-konzept/15-link-bestaetigt-handy.png" alt="15-link-bestaetigt, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> One button.</p><img src="bilder/tags-konzept/16-link-austragen-rechner.png" alt="16-link-austragen, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> One button.</p><img src="bilder/tags-konzept/16-link-austragen-handy.png" alt="16-link-austragen, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Success after withdrawing.</p><img src="bilder/tags-konzept/17-link-ausgetragen-rechner.png" alt="17-link-ausgetragen, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Success after withdrawing.</p><img src="bilder/tags-konzept/17-link-ausgetragen-handy.png" alt="17-link-ausgetragen, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Says what the person can do.</p><img src="bilder/tags-konzept/18-link-ungueltig-rechner.png" alt="18-link-ungueltig, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Says what the person can do.</p><img src="bilder/tags-konzept/18-link-ungueltig-handy.png" alt="18-link-ungueltig, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> Withdraw link invalid: its own sentence, fitting for withdrawing.</p><img src="bilder/tags-konzept/18b-austragen-ungueltig-rechner.png" alt="18b-austragen-ungueltig, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> Withdraw link invalid: its own sentence, fitting for withdrawing.</p><img src="bilder/tags-konzept/18b-austragen-ungueltig-handy.png" alt="18b-austragen-ungueltig, phone" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (desktop):</b> For comparison: the entry is hidden in “Empfänger” (not recommended).</p><img src="bilder/tags-konzept/19-variante-b-rechner.png" alt="19-variante-b, desktop" style="max-width:100%"></div>

<div style="break-inside:avoid"><p><b>Check here (phone):</b> For comparison: the entry is hidden in “Empfänger” (not recommended).</p><img src="bilder/tags-konzept/19-variante-b-handy.png" alt="19-variante-b, phone" style="max-width:100%"></div>

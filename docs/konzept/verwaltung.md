# Administration UI

As of 4.12.2026 (2nd version after acceptance). Task: a UI for the person who looks after the newsletter, modelled on
the web UI of [thermoctl](https://github.com/MagicalWig34653/thermoctl). It complements operation through the
assistant (MCP) but does not replace it. Both use **the same users, groups and rights**
(`src/benutzer.rs`, migration `0010_benutzer.sql`); the remote MCP signs in via OAuth with the same
user. So there is only one access per person.

## 1. Relation to thermoctl

| Model (thermoctl) | Adopted | Deviation |
|---|---|---|
| ![](../bilder/verwaltung/thermoctl/vorbild-uebersicht.png) | sidebar on the left (256 px) with logo row, group headings, icon per entry, at the bottom “Konto”, “Abmelden”; header bar with path (“Newsletter › Empfänger”) and button “Darstellung” (palette); large heading with one sentence below; metric tiles “Auf einen Blick”; warnings as a yellow bar | no settings search and no customisable dashboard (too few pages to need that) |
| ![](../bilder/verwaltung/thermoctl/vorbild-benutzer.png) | “Personen & Rechte” with tabs “Benutzer” / “Gruppen und Rechte”, cards per user with “Angelegt … · Letzte Anmeldung …”, choose group, “Sperren” as a restrained red button, note “Du” on one's own entry | no setting up of access by others: new users and a new passkey only via the one-time link by mail (concept 2.3) |
| ![](../bilder/verwaltung/thermoctl/vorbild-dunkel-handy.png) | dark mode with zinc tones (`oklch`, shadcn-svelte), phone view with a drawer instead of the sidebar, tiles in two columns, lists as cards | – |
| ![](../bilder/verwaltung/thermoctl/vorbild-anmeldung.png) | plain sign-in card centred, error message below the field | only “Mit Passkey anmelden”, no address or password field; additionally “Kein Passkey zur Hand?” |

Technically the same foundation as thermoctl: Svelte 5, Tailwind 4, shadcn-svelte (bits-ui), Lucide icons,
design tokens in `oklch`, dark mode via the class `dark` on `<html>` (choice “System / Hell / Dunkel” stored in the
browser), focus ring 2 px, skip link “Zum Inhalt”, drawer with focus handling and `inert`.

**No third-party branding:** the name in the bar is the name of the active customer with the addition “Newsletter” (the
first customer is called “Standard” out of the box; alone and not renamed it says only “Newsletter”), never the sender; the accent colour is the configured one
(`NEWSLETTER_ACCENT_COLOR`, example `#0054a3`), not thermoctl's turquoise. No logos, no footer
note from thermoctl.

## 2. Structure and navigation

Address: `/admin/…` (own entry page `verwaltung.html`, the reader pages stay unchanged).

```
┌──────────────┬──────────────────────────────────────────────┐
│ Beispielpraxis│ Newsletter › Empfänger                  [🎨] │
│ Newsletter    ├──────────────────────────────────────────────┤
│               │ Empfänger                                    │
│ ARBEIT        │ Wer den Newsletter bekommt und wer nicht.    │
│ ▣ Übersicht   │                                              │
│ ☺ Empfänger   │ [Suche…] [Status ▾]            [Export CSV]  │
│ ✉ Versände    │ ┌────────────────────────────────────────┐   │
│ ⇪ Import      │ │ anna@example.test  angemeldet  3.12.   │   │
│               │ └────────────────────────────────────────┘   │
│ VERWALTUNG    │                                              │
│ ⚇ Personen    │                                              │
│ ⚙ Einstellungen│                                             │
│───────────────│                                              │
│ ☺ Konto       │                                              │
│ ⇥ Abmelden    │                                              │
└──────────────┴──────────────────────────────────────────────┘
```

Entries only appear if the user has the right for them. A direct call without the right shows
“Nicht freigegeben” with a note on whom to ask (as in thermoctl).

## 3. Pages

| Page | Content | Right |
|---|---|---|
| **Anmelden** | “Mit Passkey anmelden”; “Kein Passkey zur Hand?” requests a link by address (always the same answer) | – |
| **Set up passkey** (`/admin/setup?token=…`) | greeting, device name, “Passkey einrichten”; invitation 48 h, link from the server or for a new passkey 60 min, once; signed in afterwards | – |
| **Übersicht** | tiles: subscribed, unconfirmed, last send (subject, date), delivery rate and unsubscribe rate of the last send; warnings (send paused, failures, limit of the mail provider reached, no administrator with a passkey) | `kontakte.lesen` |
| **Empfänger** | search (part of the address), filter: angemeldet, unbestätigt, abgemeldet, bereinigt, unzustellbar; paginated list; “Empfänger hinzufügen” (confirmation mail, never directly active) | `kontakte.lesen`, creating `kontakte.anlegen` |
| **Empfänger – single view** | status, origin, proof of consent (time, IP, text version), history (signup, confirmation, sends, unsubscribe, changes by staff); “Abmelden” with confirmation prompt; “Adresse ändern” (below) | `kontakte.lesen`, unsubscribing `kontakte.abmelden`, changing `kontakte.aendern` |
| **Export** | CSV of all recipients in the current filter (address, status, origin, dates) | `kontakte.export` |
| **Entwürfe** | list of drafts (before approval); “Neuer Entwurf”; writing, preview, test mail, approval (`/drafts`) | `versand.lesen` |
| **Versände** | list of approved ones only: running, paused, finished, with recipients, delivered, failed; click opens the report (`/campaigns`) | `versand.lesen` |
| **Versand – single view** | edit draft (subject, text, optionally HTML); “Test-Mail an mich” (only to one's own address); approval only with the code from the last test mail (as with the assistant); running send with progress and “Anhalten”/“Fortsetzen”; report with failures and notes | viewing `versand.lesen`, editing/test `versand.bearbeiten`, approving/pausing `versand.freigeben` |
| **Import** | upload Mailchimp export (subscribed, unsubscribed, cleaned), choose time zone; always a **dry run** with report (masked addresses) first, then “Import ausführen” with the same files | `import.ausfuehren` |
| **Personen & Rechte** | tab “Benutzer” (create via invitation link, assign groups, lock/unlock; the last administrator cannot be locked), “Gruppen und Rechte” (rights as a list with description), “Protokoll” (who changed what when) | users/log `benutzer.verwalten`, groups `gruppen.verwalten` |
| **Einstellungen** | display only: texts of the signup page, sender, public address, accent colour, version of the consent text, volume limits (per minute/hour/day). No secrets (no SMTP password, no database address). Changes still via the configuration | `einstellungen.lesen` |
| **Konto** | own name, address, groups, rights; create, rename, remove passkeys (the last one stays) | – (signed in) |

**Plain text instead of raw values.** A recipient's origin has the same name everywhere (list, single view,
history): “Anmeldeseite”, “Von Mitarbeitern eingetragen”, “Import aus Mailchimp”; one mapping in the
program (`verwaltung::herkunft_text`). The version of the consent text appears as “Stand Dezember
2026”. In the import the files are called “Angemeldete”, “Abgemeldete”, “Nicht mehr erreichbare” (the
English file name from Mailchimp is only in the hint), the time zone as a country (“Deutschland”). The
import report breaks the rows read down into new, changed, unchanged, duplicate and skipped; the
sum always equals “read”. Subscribed ones without proof of confirmation are named separately.

**Changing an address.** The new address gets the confirmation mail. Signup and consent (origin,
times, IP) remain; the history names every change with old and new address (“Neue Adresse
bestätigt: von … auf …” with time and IP). For subscribed contacts the old one applies until confirmation; the single view shows the
waiting (or expired) new address with “Neue Adresse verwerfen”. A never confirmed address (typo)
is replaced immediately and stays unconfirmed. Rejected are addresses that are already in the list, as well as
unsubscribed and cleaned ones. Unsubscribing discards an open change.

“Unzustellbar” means: the last send since the last confirmation (signup or new address) failed permanently (status stays
subscribed until the recipient is cleaned). “Bereinigt” is the status `cleaned` from the import.

## 4. Rights and security

- **Every route checks exactly one right** (table above). Without a group a user may do nothing; a locked
  user immediately loses sessions and rights. Rights are a fixed list in the program
  (`benutzer::RECHTE`), the assignment to groups is in the database.
- **Groups at the start – decision 9: decided** (Lino, 4.12.2026 11:24, question 9546432A on card
  54BF755E): proposals adopted.
  1. Staff never set addresses active without a confirmation mail.
  2. Groups “Verwaltung” (all rights) and “Adresspflege” (`kontakte.lesen`, `.anlegen`, `.aendern`,
     `.abmelden`).
  3. The link is valid for 60 minutes (decided for the password link; since the switch to passkeys, card
     37B8D811, this applies to the link from the server and the link for a new passkey).
- **Session:** cookie `nl_verwaltung` (`HttpOnly`, `SameSite=Strict`, `Secure` with https, path
  `/admin`), only the hash is in the database; ends after 8 h without use, at the latest after 24 h; the cookie has the same maximum duration (Max-Age), so the sign-in survives closing the browser.
- **CSRF:** every changing request is JSON, comes from the own origin and carries the session token
  `X-CSRF-Token`; otherwise `403` without a change.
- **Sign-in:** passkey only (WebAuthn, discoverable keys, user verification mandatory), the same answer for
  every error, throttling per IP. The first administrator is created on the server: `newsletter benutzer anlegen
  --email … --name …` prints a one-time setup link; there is no default access.
- **Last administrator:** the last active user with `benutzer.verwalten` can neither be locked nor
  taken out of their group, nor can the right be withdrawn from their group.
- **Locking yourself** is never possible, even if there are further administrators (the server rejects it). The UI
  does not offer “Sperren” on one's own page at all; for the last administrator the button is greyed out, with
  the reason below.
- **One page per person** (cards 8466046A, 325F6B9C): in the list every person only has “Bearbeiten”. The page shows
  profile, history, sign-in and devices, customers and groups and changes all of it, in every state (active,
  invited, locked, removed): name, sign-in address, groups, lock, unlock, setup link, “Von allen
  Geräten abmelden”, remove; whoever manages all customers also customers and the right “Verwaltet alle Kunden”.
- **Staff never set addresses active without a confirmation mail** (decision 9). Unsubscribed or
  cleaned contacts are not set active again; that is only possible through a new signup by the reader.
- **Log:** creating, changing or discarding an address, locking, groups, rights, unsubscribing by staff, approval, pausing and import
  write a row into `audit_log` (without addresses). What is displayed is what the person recognises: name of the
  user, name of the group, subject of the newsletter; for recipients, instead of the address, a reference
  “Empfänger ansehen”. Internal numbers do not appear.
- **Names of the rights** exist in only one place in the program (`benutzer::RECHTE`, everyday language, one
  area per right: Empfänger, Newsletter, Assistent im Chat, Verwaltung). “Konto” and “Gruppen und
  Rechte” show the same names; the technical identifiers (`kontakte.lesen` …) are seen only by this concept.
- **Test mails** go only to the signed-in user's own address.

## 5. Accessibility and appearance

Light and dark (System, Hell, Dunkel selectable), desktop and phone (below 1024 px a drawer with its own
button “Schließen”; the grey area then also covers the header bar), path in the header bar down to the
single view (“Newsletter › Versände › Sprechzeiten ab Januar”), contrast
at least 4.5:1 for text, visible focus, every field with a label, error messages with `role="alert"`
and linked to the field, heading order, focus on the content after a page change. Wording in
German, concise as in thermoctl and where possible without addressing the reader (“Empfänger hinzufügen”, “Kein Passkey zur Hand?”);
where address is needed, “Sie” as on the reader pages.

## 6. Tests

- Rust (`tests/verwaltung.rs`): missing right per route (`403`), without a session `401`, CSRF (without token,
  wrong origin, not JSON), session expiry, last administrator, creating a recipient sends a
  confirmation mail and stays unconfirmed.
- Browser (`e2e/verwaltung.mjs`, Playwright) against MariaDB and Mailpit: sign-in, invitation via the link from
  Mailpit, search/filter/unsubscribe recipients, draft → test mail → approval with code → report, import with
  dry run, create and lock users. Only addresses under `example.test`; no test clicks `mailto:`,
  `tel:` or `sms:` (the pages contain no such links; a test checks that).
- Pictures of all pages and the important states (after the test mail, wrong code, send running and
  paused, report with failures, warnings, “Nicht freigegeben”, Adresspflege, dialogs, search without
  hits, several pages, import after execution) light/dark, desktop/phone: `make bilder-verwaltung` to
  `docs/bilder/verwaltung/`.
- PDF of this concept: `make konzept-pdf` (Chromium via Playwright) to `docs/konzept/verwaltung.pdf`.

## 7. Not in this step

Changing settings, audiences/distribution lists, deletion on request (concept 4.3).

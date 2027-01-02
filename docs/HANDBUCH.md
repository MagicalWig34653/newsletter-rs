# Newsletter manual

A lean, open-source newsletter system in Rust: people sign up on a web page, confirm their signup by e-mail
(double opt-in) and can unsubscribe at any time – also with one click directly in their mail program.

**Project page (German):** <https://magicalwig34653.github.io/newsletter-rs/>

## Features (stage 1)

- **Forms (opt-in ways)** per newsletter under “Formulare”: name, tag, connection (PHP SDK or own domain), own
  choice of the confirmation mail and optionally Cloudflare Turnstile. The code dialog shows the matching snippet and
  where to put it. While testing, the form accepts only the specified test address. After a successful test,
  “Für alle freischalten” is enough (also possible without a test). A tag never has a confirmation of its own: whoever
  is already subscribed gets the tag immediately (with a short info mail; the same mail also goes out on a repeated signup without a tag, can be switched off per newsletter); everyone else gets the newsletter's one
  confirmation mail, and the same click sets the tag. The mail can be changed under “Mails an Leser”.
  Below the consent, the code links to the privacy policy: one address per form (`https://…` or
  an anchor such as `#datenschutz`), otherwise the one from the settings. Errors appear as one message below the button
  (can be styled via `.nl-status[role=alert]`).
- **Confirmation mail** can be switched off per signup way (default on): newsletter signup under “Einstellungen” and
  embedded forms under “Formulare”. A tag has no switch of its own.
  If the mail is off, the entry is valid immediately and the proof of consent is stored.
- **Several newsletters per customer:** if several are public, `/subscribe` shows a selection with a checkbox per
  newsletter; `/subscribe/<kennung>` is the page of one newsletter (non-public ones: `404`). Each chosen newsletter is
  confirmed with its own mail, has its own unsubscribe link and can be unsubscribed individually; the unsubscribe page
  then offers “Auch von allen anderen Newslettern abmelden”. With only one newsletter everything looks as described
  below. A second newsletter cannot yet be created in the administration (stage D).
- **Signup** at `/subscribe`: e-mail address, mandatory consent checkbox, hidden field against spam programs,
  optional origin via `?quelle=…`. Stored are status `pending`, time of signup, IP address, origin and version of the
  consent text (see [Proof of consent](#proof-of-consent)). New, waiting and already subscribed addresses
  get the same response. At most 5 signups per IP and minute (IPv6 per /64). Per recipient at most
  one confirmation mail goes out per 15 minutes and at most 5 in 24 hours (counted in the database,
  table `notify_log`); until then the link of the last mail stays valid. Addresses are stored, compared and written to
  in one unambiguous normal form: local part ASCII only (otherwise rejected), domain converted by IDNA to ASCII and
  lower case (`BÜCHER.example` → `xn--bcher-kva.example`). Mails always go to the stored address.
  Per customer at most 200 confirmation and link mails per hour are possible, per sender address at most 30.
  Whoever reaches the limit gets a notice. The response never reveals whether the address is known.
  Without a confirmation mail, the hosted signup page requires a passed gatekeeper (“Torwache”) check. This also
  applies to embedded HTML forms. With the PHP connection, Cloudflare Turnstile can take over the check.
- **Confirmation** via the link from the mail (`/confirm?token=…`, valid for 7 days). The page confirms by itself once
  the gatekeeper check passed (always on for these pages, independent of the switch for the signup ways); the button
  appears only without JavaScript or if the check does not pass or cannot be reached. Merely fetching the address
  changes nothing. A second opening says “already signed up”. The proof keeps `confirm_method` (`check` or `button`).
  Afterwards a
  welcome mail follows with an unsubscribe link and the headers `List-Unsubscribe` and
  `List-Unsubscribe-Post: List-Unsubscribe=One-Click`.
- **Unsubscribe** at `/unsubscribe?token=…` with a button, repeatable as often as you like. Mail programs unsubscribe
  according to RFC 8058 with a `POST` to exactly this link (body `List-Unsubscribe=One-Click`); the program handles
  that itself, without JavaScript. `newsletter::links::unsubscribe` supplies link and headers for every
  future mail.
- **New unsubscribe link**: if an unsubscribe link is invalid or `/unsubscribe` is opened without a link, you can
  enter your e-mail address and get a new link by mail (“Vom Newsletter abmelden”, with
  `List-Unsubscribe`). Mail only to subscribed addresses; the response is the same for every valid address, so that
  nobody learns whether an address is known. Hidden field against spam programs, at most 5 requests per
  IP and minute (IPv6 per /64); per recipient the same limit as for the confirmation mail.
- **Protection of the interface**: `POST /api/*` only accepts `Content-Type: application/json` (otherwise `415`) and,
  if the browser sends an `Origin`, only the origin of `NEWSLETTER_PUBLIC_URL` (otherwise `403`). This way
  other websites cannot trigger signups or link mails through their visitors. `POST /unsubscribe`
  (one-click unsubscribe) is exempt. Confirmation and link mails go out through a bounded
  queue in the background; the response does not wait for the mail server, and a send error is
  only logged. So neither response time nor status reveals whether an address is subscribed.
- **Interface**: Svelte 5, Tailwind 4 and shadcn-svelte components (bits-ui), embedded in the program as a static
  site. German with the formal “Sie”, light and dark, usable from 320 px, contrast at least 4.5:1.
  Name and accent colour come from the configuration; the colour is adjusted automatically for both modes so that
  the contrast is sufficient. The signup page is designed like the other reader pages under “Mails an Leser”
  (texts and images above and below the form; the form is a fixed block).
  Every state of the reader pages (confirm, unsubscribe, preregistration, errors; „Weitere Seiten“) and the notice to a
  person who already has an account can be changed there too; buttons and field labels are one block, movable but not
  removable. Still fixed: mails for resetting a sign-in, the fallback pages without JavaScript and messages of form checks.
- **Security**: strict Content Security Policy without third-party sources, `nosniff`, `Referrer-Policy:
  no-referrer`, `Cache-Control: no-store` on all API responses.
- `GET /health` reports that the process is alive; `GET /ready` checks database and schema (`/healthz` is an alias).

**Filtering lists.** „Versände“ (period, state, tag, subject), „Personen“ (role; state: active, not set up, blocked,
removed; name or address), „Tags“ (name)
and „Formulare“ (confirmation mail, name) have the same bar as „Empfänger“: search, „+ Filter“, chips, a sentence with
the number of hits and saved views. The filter is part of the address of the page. The assistant passes the same filters
to `campaign_list`, `people`, `tags`, `optin_ways` and the `saved_view_*` tools (`list`).

## Several newsletters

One instance manages any number of newsletters. Each has its own recipients, campaigns, mail servers, people and
groups, its own accent colour, its own self-designed signup page at `/c/<kennung>/subscribe` and its own
website connection. Whoever manages all newsletters (the first person from the setup) creates newsletters under
“Newsletter”, switches between them in the bar and invites the administrators per newsletter. The first newsletter is
the previous one: its pages stay at `/subscribe`.
With every tool the assistant takes the newsletter (`newsletter`), and with `newsletters` it lists the permitted ones.
The earlier names (`kunde`, `customer`, `kunden`, `customer_*`, `person_customers`, `newsletter_liste`) remain valid for
one more version; `newsletter_liste` is now called `campaign_list`.

The key of the website connection belongs to the newsletter and is maintained under “Einstellungen”. Site Key and
Secret Key of Cloudflare Turnstile belong to the form and are entered under “Formulare” on the respective form.

## Proof of consent

For each address the program stores in the table `contacts`:

| Item | Column |
|---|---|
| Time of signup | `signup_at` |
| IP address at signup | `signup_ip` |
| Time of confirmation | `confirmed_at` |
| IP address at confirmation | `confirm_ip` |
| Confirmed by the check or the button | `confirm_method` |
| Source of the signup (`?quelle=…`, otherwise `website`) | `source` |
| Version of the consent text | `consent_text_version` |

Per newsletter (`abos.consent_wording`) also what the person agreed to: the sentence next to the box, or with several
newsletters the question, every chosen newsletter with its description and the note on unsubscribing. A website passes
its own sentence on (`consentText` of the PHP library); without it the contact shows „Wortlaut nicht übermittelt“.
The confirmation mails that went out are kept with subject and text (`confirmation_mails`), without the secret part of
their links. Somebody subscribed again by the administration has seen no form: the version stays empty and the contact
shows „Bestätigung per Mail nach Wiederanmeldung durch die Verwaltung“.

### Deletion periods

Under **Einstellungen → Löschfristen** (right “Empfänger löschen” for all recipients) a newsletter can delete old
addresses by itself. It is **off** until somebody switches it on; an update switches nothing on and deletes nothing. The
page first says how many addresses are affected today, and nothing is switched on when there are more by now.

| Who | When |
|---|---|
| Never confirmed (no newsletter, no tag) | At the latest 30 days after the link in the confirmation mail expired (fixed) |
| A new address nobody confirmed | The same; the person stays with the address in use |
| Unsubscribed from everything, no tag confirmed since | After the end of the n-th year after unsubscribing, 1 to 10 years, suggested 3 |

The first addresses go 24 hours after switching on or changing the period at the earliest, then the program checks every
hour. Subscribers, undeliverable addresses and people with an open confirmation stay. An address goes with history, tags
and proof of consent; reports and the audit log keep numbers only. It is not blocked: the person may sign up again. While
the periods are on, the confirmation mail to new addresses says so; an own text says it with the placeholder
`{{deletion_note}}` (empty while they are off). In the assistant: `deletion_periods`, `deletion_periods_save`.

Times in UTC. The IP address is determined as for rate limiting (see
[Reader IP behind proxies](#reader-ip-behind-proxies)). If a waiting, unsubscribed or cleaned address signs up
again, status and proof stay unchanged until the new link is confirmed; until then the new signup is only an
open request (`request_*`). Only the confirmation adopts it as proof. So someone who merely knows the address
cannot undo an unsubscribe, and a later import does not reactivate the contact.

Images of all page states: [`docs/bilder/stufe1/`](bilder/stufe1/).

## Routes

| Method | Path | Purpose |
|---|---|---|
| GET | `/subscribe`, `/subscribe/{kennung}`, `/confirm`, `/unsubscribe` | Interface |
| POST | `/unsubscribe?token=…` | One-click unsubscribe (RFC 8058), also without JavaScript |
| GET | `/theme.css` | Colours from the configuration |
| GET | `/c/{kennung}/subscribe`, `…/confirm`, `…/unsubscribe`, `…/theme.css` | the same for further newsletters |
| GET | `/api/settings` | Sender name, accent colour, published signup page, public newsletters, links to privacy policy and legal notice |
| POST | `/api/subscribe` | Signup (JSON); with signup protection switched on, additionally `protection` (response of the widget) |
| GET | `/protection/api.js` | Widget of the signup protection (gatekeeper core), also under a customer's domain |
| POST | `/protection/v1/challenge`, `/protection/v1/solve` | Fetch the challenge and submit the solution (by the widget, CORS for registered websites) |
| GET/POST | `/api/confirm` | Check link / confirm |
| GET/POST | `/api/unsubscribe` | Check link / unsubscribe |
| POST | `/api/unsubscribe-link` | Request a new unsubscribe link by mail (JSON) |
| POST | `/api/website/subscribe` | Signup via the website's server (signed, with Turnstile; [below](#signup-via-the-websites-server-php-library)) |
| GET | `/health` | Process is alive (without dependencies) |
| GET | `/ready` | Ready: database reachable, all migrations applied (`/healthz` is an alias) |

For container health checks, `newsletter healthcheck` checks `/ready` itself (the image contains neither a shell
nor curl): exit code 0 only on status 200. It only needs `NEWSLETTER_LISTEN`.

**Protection against bots** (cards C613767C, 93BCF6BA, 91DB21BA): its own page in the administration. Per entry point
(signup page under the system address, under your own domain, forms with gatekeeper, forms with Turnstile) it shows
what was accepted in the last 30 days and why things were rejected. Every form has exactly one protection: none, the
built-in gatekeeper or Cloudflare Turnstile (`bot_protection`: `none`, `torwache`, `turnstile`; the old field
`turnstile` is still accepted). With the gatekeeper the browser solves a short computing task; without a solution
`/api/subscribe` responds with `422` (`feld: "protection"`). The sensitivity can be chosen per entry point. The
gatekeeper has its own block list (nothing is accepted from there), exceptions and three public lists (Tor, Spamhaus
DROP, data centres), which are off by default and only make the task harder. The program downloads an enabled list
daily (Spamhaus DROP: © The Spamhaus Project SLU; data centres: X4BNet/lists_vpn). Via MCP: `signup_protection`,
`signup_protection_save` and `optin_way_save`.

A tap on a reason under “Warum abgewiesen” shows website, form and step (“Prüfung gestartet” or
“Anmeldung abgeschickt”); a website rejected as foreign can be allowed there after a confirmation prompt. Via MCP:
`signup_protection_rejections`. Stored are only the host name of the website, form, step, reason and count per day,
no IP address and no page address, at most 20 host names per newsletter and day (the rest counts as “weitere”).
The host name is reported by the browser, it can be forged.

The status line “Sicherheitsprüfung abgeschlossen.” is invisible by default; errors of the check are always shown.
It can be made visible per newsletter and per embedding (signup page, individual form) with `status_line_save`
(`value`: `visible`, `hidden`, `default`), on the page “Schutz vor Bots” or `POST /admin/api/signup-protection/status-line`; embedded forms
follow without new code (exception: code from version 0.22 to 0.24 stays hidden until it is inserted again). An
own `data-status` on the field `nl-check` takes precedence: `screen-reader` shows only errors, `hide-complete` hides
the completion message, `always` or `visible` shows it.
Images and browser test: `make protection-images`.

## Configuration

| Variable | Default | Meaning |
|---|---|---|
| `DATABASE_URL` | – (required) | MariaDB/MySQL, e.g. `mysql://nutzer:passwort@db:3306/newsletter` |
| `NEWSLETTER_ENCRYPTION_KEY` | – (required) | Key for the secrets in the database: mail server passwords, Claude, website and DKIM keys, Turnstile Secret Keys, second sign-in step (32 bytes, Base64; generate with `openssl rand -base64 32`). If it is lost, all of that has to be entered, generated or set up again; never put it in the repo |
| `NEWSLETTER_LISTEN` | `0.0.0.0:8080` | Address and port |
| `NEWSLETTER_PUBLIC_URL` | – (required) | Public address for links in mails; the program does not start without it |
| `NEWSLETTER_PASSKEY_RP_ID` / `NEWSLETTER_PASSKEY_ORIGIN` | from `NEWSLETTER_PUBLIC_URL` | Only if the administration runs under a different address: domain or origin of the passkeys. Passkeys only work with `https://` and a name (locally `http://localhost`), not with an IP address; otherwise administration and assistant sign-in are off. |

Everything else is in the database and maintained in the administration: colour, texts and consent version of the
signup page, sender and outgoing mail server, addresses for report and test mails, proxies, assistant access,
photo sources, the key of the website connection and, per form, Site Key and Secret Key of Turnstile. The texts
appear as plain text (no HTML).
A variable that is not set or empty yields the default value.

Fixed are log level (`info`, output to stderr), attempts per recipient (4), interval of the send runs
(5 s), verification address of Turnstile, image and the limits per instance (1 CPU, 256 MB). Only adjustable in the
Swarm: `NEWSLETTER_REPLICAS` (number of instances, default 1) and `NEWSLETTER_BEVORZUGTER_NODE` (node with its own
service and own port, the general service remains as a fallback; empty: the Swarm distributes freely), plus
`NEWSLETTER_BEVORZUGT_REPLICAS` (number of instances on this node, default 1) and `NEWSLETTER_BEVORZUGT_PORT` (own port,
default 38091), see the [deploy guide](deploy-anleitung.md#replicas-and-preferred-node).

The configuration of a deployment (name, colour, texts, addresses, credentials) lives outside this repo
(environment file on the server and database); here there are only neutral example values.

The program creates the database tables itself at startup (`migrations/`).

### Mail server and sender

Outgoing mail server, send limits and sender are not in the environment but in the database. Under “Mailserver”
there is only the access (server, sign-in, limits), under “Absender” name, address, reply address, the mail server
and the DKIM way (“Newslettersystem signiert selbst” or “Schlüssel vom Mail-Anbieter”). With your own key, the
page also checks an arrived test mail for a valid signature. For each sender the
administration shows the DNS records (SPF, DKIM, DMARC, MX) for copying, with a live check per record; as long as it
does not fit, test mail and approval warn.

Mail servers and senders belong to the whole installation: only someone who manages all newsletters may create,
change, delete them and choose the default. Exactly one sender is the default; a newsletter can be assigned a
different one (right `mailserver.verwalten`). Campaigns, confirmation, welcome and unsubscribe mails go out through
the mail server and sender of the newsletter; an approved send keeps the checked one. Whoever does not manage all
newsletters sees no credentials. Passwords and DKIM keys are stored in the database only encrypted
(`NEWSLETTER_ENCRYPTION_KEY`) and never come back to the interface. “Test-Mail an mich” checks a mail server
with a mail to the signed-in person, “Verbindung testen” checks connection and sign-in without sending anything.
In the assistant: `mail_servers`, `mail_server_check`, `mail_server_test`, `mail_server_save`, `mail_server_delete`,
`senders`, `sender_dns`, `sender_test`, `sender_signature_check`, `sender_assign`, `sender_save`, `sender_default`,
`sender_delete` (passwords only in the administration). Concept: [docs/konzept/senders.md](konzept/senders.md).

**Bounces.** Under “Mailserver” → “Rückläufer” → “Einrichten” you set the mailbox (IMAP) in which
non-delivery reports arrive. It is read every 5 minutes without deleting anything or marking it as read;
recognised reports appear in the report of the send under “Nicht zustellbar”. POP3 is not supported. With a
sender address on a foreign domain, the reports only end up in this mailbox once the program's DKIM key is
published at the domain (`docs/konzept/send-as-domain.md`).

**Sending again after an outage.** The report of a finished send groups the failed addresses: certainly not delivered
(refused for now, or the server could not be reached), unclear (the connection broke or the answer was unintelligible,
so the mail may have arrived) and address does not work (refused for good, or returned). „An die N nicht Erreichten
senden“ sends the same mail to the first group, and to the unclear ones only with the tick. It needs the right to
release, no new test mail, and nothing is queued while the mail server still does not answer. Who has unsubscribed
since is skipped. A broken connection after the hand-over is never retried by itself.

## Reader IP behind proxies

Rate limiting and proof of consent need the reader's IP address. If the program is behind your own
proxies (reverse proxy, load balancer), you name their addresses or networks in the administration under “Server” at
“Zusätzliche Proxys” (CIDR, IPv4 and IPv6, comma-separated). Connections from private networks (Docker, company
network) count as your own proxy anyway:

- **No proxy entered and no connection from a private network:** trust no header; the address of the connection applies.
- **Connection from an entered proxy:** `X-Forwarded-For` is read from right to left; the first
  entry that is not an entered proxy counts. If the chain is empty or contains an
  invalid entry, the address of the connection applies; if it consists only of entered proxies, the outermost
  entry.
- **Connection from another address:** the header is ignored – so nobody can fake someone else's IP.

**Only enter your own proxies**, never entire foreign networks or `0.0.0.0/0`: every entered address
may determine the reader IP. An invalid entry is rejected on saving.

### Signup via the website's server (PHP library)

So that the address of the newsletter system stays hidden, the website's server receives the form
and passes it on with the PHP library [`sdk/php`](../sdk/php/README.md) to `POST /api/website/subscribe`:

- **Key:** every request is signed with the customer's key (key file under “Domains & Website”, “Adresse in E-Mails”)
  (HMAC-SHA256 over time and content, headers `X-Newsletter-Time` and `X-Newsletter-Signature`, at most 5 minutes
  deviation). Without a valid signature: `401`, nothing happens. Without a key this way is off (`404`).
- **Reader IP:** the library sends the reader's IP along as `reader_ip` (from `REMOTE_ADDR`, behind the website's own
  proxies from their header). This IP is the one rate-limited, passed to Turnstile and stored as proof of consent,
  not that of the website server. The website server therefore does **not** belong in
  the proxies.
- **Turnstile:** the website's form shows the Turnstile widget; its response is sent along as `turnstile`.
  The program checks it with the Secret Key of the form (field `form` in the call, page “Formulare”) and the reader IP
  at Cloudflare; without `form` with the customer's earlier Secret Key. Not passed:
  `422` with `field: "turnstile"`; Turnstile unreachable: `503`, nothing stored.
- Then as with `/api/subscribe`: honeypot `website`, check of address and consent, double opt-in mail (can be switched
  off, then `"immediate": true` in the response). The earlier names (`/api/website/anmelden`, `interesse`, headers
  `X-Newsletter-Zeit`/`-Signatur`) remain valid for already embedded libraries, with the earlier responses.

Evidence: Rust tests `website_anmeldung_*` (`tests/api.rs`), PHP tests `sdk/php/tests/client_test.php` and E2E test
`p_php_bibliothek_der_website_meldet_mit_schluessel_und_turnstile_an` (PHP library as a process against the
program, Turnstile as a fake, mail in Mailpit).

### HTML of the sign-up forms

The fields of a form can come from the newsletter system: the website holds two lines of code, and a change shows there
without setting the code again. Choose „Felder aus dem Newslettersystem“ in the form (the default for new forms);
„Felder auf der Website“ keeps the complete code in the page. An existing form changes only after the new code is on the
website. PHP forms have no HTML here.

On the page „Formulare“, „Vorlage bearbeiten“ opens the HTML that all forms of the newsletter share. A form gets HTML of
its own through „Bearbeiten“ → „Aussehen“ → „Eigene Vorlage für dieses Formular“; „Wieder die Vorlage verwenden“ goes
back and keeps the own HTML for later. Heading, button text and consent sentence are set per form.

| Placeholder | Filled with |
|---|---|
| `{{heading}}` | the heading of the form |
| `{{button_label}}` | the button text, else „Anmelden“ |
| `{{consent_text}}` | the consent sentence of the form; stored with every sign-up |
| `{{privacy_url}}` | the privacy address, only as the whole `href` of a link |

The classes starting with `nl-` are styled by the CSS of the website. Scripts are not allowed; a line that is refused is
named under the field, and nothing can be published until it is fixed.

- **Draft:** typing is saved by itself. The websites change only with „Veröffentlichen“.
- **Preview:** shows phone or computer and the states „Leer“, „Fehler“ and „Gesendet“. „Aussehen laden“ takes the styles
  of a page of the newsletter's website (the website must be entered under „Schutz vor Bots“). The address field suggests
  the entered websites; with exactly one it is already filled in. Nothing is loaded before the button is pressed. The preview sends nothing
  and is not counted.
- **On the real page:** „Auf der echten Seite ansehen“ gives a link to a page of your website that shows the draft for an
  hour, only to whoever opens the link. Nothing is sent there. The form must be embedded with „Felder aus dem
  Newslettersystem“ and the page opened once.
- **Going back:** „Vorherige Version“ lists the earlier publications, down to the shipped template.
  „Als Entwurf wiederherstellen“ brings one back as a draft, which then has to be published.
- **Right:** changing needs „Formular-HTML bearbeiten“; whoever may see recipients can look. Publishing asks for the
  passkey again.

The assistant does the same with the `form_template` tools ([`form-templates.md`](form-templates.md)).

## Sending

A campaign is created as a draft, can go as a test mail to a single address and is then
approved. Approval creates exactly one delivery for every contact with status `subscribed` (never for `unsubscribed`
or `cleaned`) (unique per campaign and contact; a second call changes nothing). A background task in the program works
through the waiting deliveries. There is no public HTTP interface for this yet; it is controlled via an
internal subcommand with the same configuration as the program:

```sh
newsletter campaign create --subject "Betreff" --text text.txt [--html text.html]   # prints the ID
newsletter campaign update ID --subject "Betreff" --text text.txt [--html text.html] # drafts and paused ones
newsletter campaign test ID pruefer@example.test   # test mail to exactly one address; the approval code at its top
newsletter campaign approve ID CODE                # approve with the code of the last test mail, prints the number of deliveries
newsletter campaign pause ID | resume ID [CODE]    # pause, resume (CODE only after a text change)
newsletter campaign report ID                      # report as JSON
```

**Test mail and approval:** the test mail (“[Test] …”) starts with a notice box: how many
subscribed recipients the campaign would get on approval, and a 6-digit **approval code**. The code
is random, appears only in the test mail and is valid only for exactly this version (subject, text, HTML): every
change needs a new test mail. Approval works – via the subcommand as via the assistant – only
with this code; a second approval is an error. After 5 wrong entries the code is no longer valid; only
a new test mail brings a new one. If there are no subscribed contacts, approval refuses
and the campaign stays a draft. The unsubscribe link of the test mail is replaced by a notice (“steht
nur im echten Newsletter”), so there is no link leading nowhere.

**Report:** once a campaign has been sent completely, exactly one mail “Versand abgeschlossen: Betreff”
goes to the addresses under “Einstellungen” at “Bericht nach dem Versand an” – with sent, skipped and the unreachable
addresses with the reason in plain language (e.g. “Postfach gibt es nicht”, “Postfach ist voll”), without codes of the
mail server. If your own outgoing mail server was unreachable or the mail could not be built, the
report says so instead of blaming the address. The raw text stays only in the report of `campaign report`;
the assistant does not get it either. If an address is wrong, outdated or unknown, the report
and `bericht` end with the same hint: enter a correct address in the administration with “Empfänger hinzufügen”,
or the person signs up themselves on the website. With a full mailbox, rejection or system errors the hint is
missing because it does not fit there. The server's instructions tell the assistant the same, so that it does not
suggest another way.

Every recipient gets their own mail: text (`text/plain`), with an HTML version as `multipart/alternative`.
The system appends a footer with the personal unsubscribe link and sets `List-Unsubscribe` and
`List-Unsubscribe-Post`. Whoever unsubscribes or is cleaned after approval is skipped (status `skipped`).

Without an address under “Bericht nach dem Versand an” there is no report.

- **Rate limiting:** at most as many mails per minute, hour and day as the mail server allows (in the administration per
  mail server; `0` = no limit). The limits are calculated from the send times in the database (sliding
  windows across all campaigns of the same mail server) and therefore also apply across restarts.
- **Errors:** temporary errors (SMTP 4xx, connection errors) are retried after 1, 5 and then every 30 minutes
  until four attempts are reached. Permanent errors (5xx) count as
  failed immediately. The report names address and error text.
- **No double sending:** per database only one run is ever active at a time (named lock).
  Each delivery is marked as `sending` in its own transaction before the mail server is called
  (`SELECT … FOR UPDATE SKIP LOCKED`). If the program aborts in the middle of sending, it stays in this state;
  after 10 minutes it is reported as failed (“Versand unterbrochen … Zustellung unklar”) and
  **not** sent again. Better once not delivered and reported than twice.
- When all deliveries are done, the campaign changes to status `done`.

## Import from Mailchimp

Existing contacts can be taken over from Mailchimp's CSV export. The import sends **no**
mails (neither confirmation nor welcome) and only needs `DATABASE_URL`.

**Export:** in Mailchimp, request the export under *Audience → Export audience → Export CSV*. The result
is a ZIP with one CSV file per status: `subscribed_email_audience_export_….csv` (subscribed),
`unsubscribed_…` (unsubscribed), `cleaned_…` (cleaned, permanently undeliverable) and possibly
`nonsubscribed_…`. The click path including the trial run is in the
[deploy guide, step 8](deploy-anleitung.md#8-import-contacts-from-mailchimp).

```sh
newsletter import mailchimp --zip export.zip \
  [--zeitzone Europe/Berlin] [--einwilligung-version mailchimp-import] \
  [--ohne-bestaetigung uebernehmen|ueberspringen] [--json] [--ausfuehren]
```

The ZIP is not unpacked; the administration (*Import*) also accepts it directly. `nonsubscribed_…` and SMS data
are not taken over and are named in the report; a CSV that cannot be assigned to any kind aborts. Instead of
the ZIP, the unpacked files can be given individually: `--angemeldet CSV --abgemeldet CSV --bereinigt CSV`.

Every file is optional, at least one is required. **Without `--ausfuehren` it is a trial run**: nothing is
stored, you only get the report. With `--ausfuehren` everything runs in one transaction – all or
nothing. A file that cannot be read (e.g. wrong number of columns) aborts before saving, with
file and line number and an exit code ≠ 0.

**Reading:** columns are found by their name (case does not matter); only
`Email Address` (also `E-Mail-Adresse`) is required, missing and unknown columns are fine. A file with
`UNSUB_TIME` or `CLEAN_TIME` is not accepted as subscribed. BOM, CRLF and quoted fields
with commas or line breaks are processed. Times (`YYYY-MM-DD HH:MM:SS`) are taken in the time zone
from `--zeitzone` (default Europe/Berlin, as in the administration and with the assistant) and stored in UTC.

**Rules:**

- The file determines the status: subscribed → `subscribed`, unsubscribed → `unsubscribed`, cleaned → `cleaned`.
  Cleaned contacts, like unsubscribed ones, never get a mail. If an unsubscribed or cleaned
  address later signs up itself through the form, the normal double opt-in runs.
- Proof of consent: `OPTIN_TIME` → `signup_at`, `OPTIN_IP` → `signup_ip`, `CONFIRM_TIME` →
  `confirmed_at`, `CONFIRM_IP` → `confirm_ip`, `source` = `mailchimp-import`, `consent_text_version` from
  `--einwilligung-version`. `UNSUB_TIME` or `CLEAN_TIME` → `unsubscribed_at` (for cleaned contacts the
  time of cleaning).
- Subscribed ones without `CONFIRM_TIME` are taken over (`confirmed_at` stays empty) and counted; with
  `--ohne-bestaetigung ueberspringen` they are not taken over.
- Duplicate addresses (ignoring case and surrounding spaces) are merged, also across
  files: inactive wins (cleaned before unsubscribed before subscribed), with the same status the earliest
  signup.
- Reconciliation with the database: a contact unsubscribed or cleaned here **never** becomes
  active through the import (an unsubscribed one can still be cleaned). An active contact (waiting or subscribed)
  becomes inactive through a row from the unsubscribed or cleaned file – unless they have confirmed again here
  after that unsubscribe (`confirmed_at` newer than `UNSUB_TIME`/`CLEAN_TIME`); then they stay active and are counted
  separately. A waiting contact is subscribed by a subscribed row and takes over the proof from
  Mailchimp. The proof of an already subscribed contact is never overwritten.
  Empty proof fields are filled in, but only for contacts that come from Mailchimp.
- **Tags:** the column `TAGS` is taken over, missing tags are created. They count when sending: a send to
  a tag reaches all subscribed people with this tag, no matter where the tag comes from. Unsubscribed people and
  those who already have an entry for the tag do not get it; without the right to set or create tags, only the
  addresses are imported. Other columns (name, notes, geodata etc.) are not taken over and are named in the report.
- Every new contact gets an unsubscribe token. A second run with the same files changes nothing.
- Invalid or empty addresses are skipped, unreadable times or IP addresses stay empty;
  the report names both with file, line number and shortened address (`a…@example.test`).

**Report** (text in German, machine-readable with `--json`): rows read per file, newly created per
status, changed per kind (e.g. `pending -> subscribed`), unchanged, merged duplicates, without
confirmation time, signed up again after unsubscribing and therefore kept active (also counts as unchanged),
skipped rows and details left empty with the reason – and whether it was saved
(“Trockenlauf – nichts gespeichert”). Trial run and real run deliver the same numbers.

**Real export files never belong in the repo.** They contain personal data; `.gitignore` excludes
common export names. Invented test data is under `tests/fixtures/mailchimp/`.

## Operation by the assistant (MCP)

An AI assistant such as Claude operates draft, test mail, approval, pausing, report and the import from Mailchimp
via MCP (Model Context Protocol). In production this is a **public endpoint `/mcp`** (Streamable
HTTP), protected with OAuth; `newsletter mcp` speaks the same tools over stdio and only serves local
tests. The configuration is the same as for the subcommand `campaign` (database, keys; mail server from the database), plus:

| Variable | Meaning |
|---|---|
| `NEWSLETTER_MCP_IMPORT_DIR` | Folder with the Mailchimp export files. Imports only come from this folder (no absolute paths, no `..`); without an entry the import via the assistant is off. |

The rest is in the database and maintained in the administration:

- **Test addresses** (“Einstellungen”, “Test-Mails des Assistenten an”, separated by commas): test mails only go to
  these addresses; without an entry there is no test mail and therefore no approval either.
- **Report** (“Einstellungen”, “Bericht nach dem Versand an”): also applies without the assistant.
- **Photos from the chat** (“Server”, “Erlaubte Quellen”): origins from which `foto_uebernehmen` may load photos
  (e.g. `https://chat.example.test`). Only the download links of the chat attachments; without an entry taking over
  photos from the chat is off.
- **Assistant access** (“Server”): switches on `/mcp` with OAuth; otherwise there is no network access. Requires
  `https://` in `NEWSLETTER_PUBLIC_URL` (except `localhost`) and an address without a path.

Tools:

| Tool | Effect |
|---|---|
| `entwurf_speichern` | Create a draft (without `id`) or change it; sends nothing |
| `test_mail_senden` | Test mail to a test address (without one to the first one entered, so the assistant does not have to ask); names the number of recipients on approval. The assistant does **not** get the approval code, it is only in the test mail |
| `freigeben` | Send to all subscribed; only with the approval code that the person reads out from the test mail |
| `anhalten` / `fortsetzen` | Pause and resume sending; mails already sent stay sent |
| `send_unreached` | Send a finished newsletter again to those an outage kept it from; without `confirm` it only says whom, unclear ones only with `include_unclear`, dead addresses never |
| `bericht` | State, sent, waiting, skipped, unreachable addresses with reason; for a draft the number of recipients on approval |
| `check_draft` | Spam assessment of the saved draft (own rules on links, subject, images, sender); `test_mail_senden` includes the hints. The same appears on the draft under “Test und Freigabe”. Only a warning, nothing goes to third-party services |
| `overview` | the numbers of the overview (subscribed, unconfirmed, unsubscribed, undeliverable) and the series of the three charts for `30d`, `12m` or `all`; the series of the sends only with the right to read sends |
| `campaign_list` | the last 20 sends with number, subject, state and counts – for a new conversation without a number |
| `import_mailchimp` | without `ausfuehren_code` a trial run with report and code; with the code of the trial run it is saved |
| `media_upload` | Store an image or PDF from the chat via the attachment's download link in “Medien”; returns a link and ready HTML for `entwurf_speichern`. `foto_uebernehmen` is the old name for it |
| `media_list` / `media_get` | Images and PDFs with link, size, description, views and used storage; per file the campaigns that show or link it |
| `media_update` | Change the description of an image |
| `media_replace` / `media_restore_previous` | Replace the file (the link stays; for sent mails only with `confirm`) and restore the earlier version for 30 days |
| `media_delete` | Delete an image; for images in use only with `confirm` |
| `deletion_periods` / `deletion_periods_save` | Show whether old addresses are deleted after a period and how many are due; switch it on or off after a yes to the number |
| `optin_ways` / `optin_way_save` / `optin_way_delete` | List, create or change (with code and place of installation) and delete forms for websites |
| `form_template` / `form_template_save` / `form_template_discard` / `form_template_publish` / `form_template_restore` / `form_template_use_newsletter` / `form_template_look` / `form_template_preview_link` | Read the HTML of the forms (template of the newsletter or own HTML of a form), save or drop a draft, publish it, bring back an earlier version, return a form to the template, load the look of the website for the preview, get a link that shows the draft on the real page for an hour; publishing and returning only with `confirm: true` |
| `optin_way_test` / `optin_way_publish` | Set the test address and, after a successful entry, unlock for everyone |
| `optin_way_link_address` | Set the address for confirmations per form (default, own domain (DNS), via your website); read: `optin_ways` |
| `newsletter_aendern` | Change the name (right “Name eines Newsletters ändern”, in the administration on the page “Newsletter”) or identifier (right “Kennung eines Newsletters ändern”) of a newsletter |

Every response comes as text and structured; the structured version additionally contains the text in the field
`meldung`, because some clients only pass that one on to the model.

**Flow in the chat:** the person sends text, the assistant saves the draft and sends a test mail
to their test address. It tells them how many recipients the campaign would go to. They read the test mail, give
the approval code from the notice box and say “an alle senden” (send to all). If they notice a mistake during
sending, the assistant pauses. Once everything has been sent, the report comes by mail to the addresses under
“Bericht nach dem Versand an” (without an entry no mail; `freigeben` then says so). Test mails exist only for drafts.

**Protection against unwanted sending:** only someone who has read the test mail can approve: the code is random
and appears only there, not in the response to the assistant. It is valid only for the tested version
(fingerprint in `campaigns.tested_hash`); every change needs a new test mail. The subcommand
`campaign approve` requires the same code. After 5 wrong codes (both ways together) the code is no longer
valid; the response then says that a new test mail is needed. So the code cannot be
brute-forced. A second approval and an approval without subscribed contacts
are errors; the campaign then stays a draft. `freigeben` and `fortsetzen` are marked as consequential
(`destructiveHint`). The import only saves with the code of a trial run with exactly the same
files (content) and settings.

**Media (images and PDFs for mails):** under “Medien” you upload images and PDFs and copy their permanent link; the same
works via the assistant. PDFs (at most 15 MB) stay unchanged and are only linked in mails, never attached: in a draft you
pick them in the text block (“PDF verlinken”) or in the button block (“PDF aus „Medien“ wählen”). For images: JPEG, PNG, GIF and WebP up to 15 MB are accepted. Photos are rotated according to the Exif
information, reduced to 1200 pixels width and saved again as JPEG – without Exif data such as place of capture and
device. PNG with transparency stays PNG, GIF up to 1 MB stays unchanged (larger ones: only the first frame), HEIC is
rejected with instructions. On upload the dialog shows before and after (size, format, pixels) and what changed in the
file name in the link; images can also be dragged into the dialog. The images are in the database (table `media`) and
publicly reachable at `<public address>/media/<random>/<file name>`; in mails the customer's “Adresse in E-Mails”
appears.
“Ersetzen” keeps the link and retains the previous version for 30 days. Deletion is only manual; if an image is used
in a campaign, the program asks first. Mail programs may cache an image for one day.

If the person sends a photo in the chat, the assistant gives `media_upload` the download link of the attachment. The
program only loads from the permitted sources (“Server”, “Erlaubte Quellen”) (without redirects, at most 15 MB, 20 s).
**Storage:** every newsletter may keep 500 MB of media (1 MB = 1,000,000 bytes; previous versions count).
“Medien” shows a bar with what is used, warns from 90 % on and locks uploading when it is full, also for the
assistant. Only who manages all newsletters changes the limit: “Newsletter” → “Bearbeiten”, or
`newsletter_settings_save` with `storage_limit_mb`.

Photos from the time before the media (table `fotos`, links `/photos/<random>.jpg`) are taken over into “Medien” by the
update; the old links keep working. If you use the PHP library on your own website: download the library and
`newsletter.php` again, so that PNG and GIF images also arrive with the correct file type and PDFs with their own file
name.

Other images still work as a link to a publicly reachable image (`<img src="https://…">`, e.g. from
the website's media library). `entwurf_speichern` rejects embedded (`data:`), local or `http://` images with
an explanation, because mail programs do not show them reliably. Reasons and limits are in
[docs/entscheidungen.md](entscheidungen.md).

**Access (OAuth, built like thermoctl):** the assistant finds the built-in OAuth server via
`/.well-known/oauth-protected-resource` (also with `/mcp` appended) and `/.well-known/oauth-authorization-server`. It
registers itself at `/oauth/register` (public clients only, redirect `https://` or
`http://localhost`); this does not yet give it any right. At `/oauth/authorize` a person signs in with their
user (concept 2.3) and consents; code flow with PKCE `S256`, `resource` is required and must be
`<public address>/mcp`. `/oauth/token` exchanges the code (5 minutes, exactly once) for an
access token (1 hour) and a refresh token (30 days, replaced at every renewal). A code presented twice
or a reused refresh token blocks the whole sign-in; `/oauth/revoke`
revokes it (RFC 7009). Tokens are stored in the database only as SHA-256.

The scopes are the rights of the user groups: `assistent.lesen` (`bericht`, `campaign_list`, `check_draft`) and
`assistent.versenden` (all other tools). In addition every tool requires the same right as the
administration (for example “Versände freigeben” for `freigeben`), only for the newsletters for which both apply. A
token only carries rights the person has themselves; every request checks lock and rights again. `tools/list` shows
only permitted tools, a call without a matching scope gets `403` with
`WWW-Authenticate: Bearer error="insufficient_scope"`. Without a token or with an invalid one,
`/mcp` responds with `401` and points to the metadata via `resource_metadata`. A foreign
`Origin` header results in `403`; `GET /mcp` results in `405` (no SSE stream, every response comes as JSON). The
actual sending runs as always in the background of the main program.

**Connecting in production:** enter the connector URL `https://<public address>/mcp` in Claude or Todolino
and sign in; steps and quick check in the [deploy guide, step 6](deploy-anleitung.md#6-connect-the-assistant).
Users are created with `newsletter benutzer anlegen --email … --name …`; the person sets up a password or a passkey
via the printed link (60 minutes, once). Both work on the page “Assistent verbinden”.

### Sign-in: password or passkey

- **Password:** at least 12 characters, no special characters required, common and obvious passwords are
  rejected (local list), stored as Argon2id. On an unknown device a six-digit code by e-mail is additionally
  required (10 minutes, five attempts); the device can be remembered for 90 days.
- **Second factor (optional):** authenticator app with 10 recovery codes; it replaces the code by mail.
  People with rights over all newsletters may only use a password with a second factor.
- **Passkey:** as before, equivalent.
- **Mail server down:** passkey and second factor keep working. Otherwise on the server:
  `newsletter benutzer link --email <address>` prints a sign-in link,
  `newsletter benutzer zweistufig-aus --email <address>` switches off the second factor.

For the import via the assistant, mount a directory of the server read-only into the app container
(e.g. `- /srv/newsletter/import:/import:ro` under `volumes:`) and set `NEWSLETTER_MCP_IMPORT_DIR=/import`.
For local tests, `"command": "newsletter", "args": ["mcp"]` (stdio) with all variables
in `env` also works.

## Operations

### Swarm (standard way)

Stack [`deploy/swarm/stack.yaml`](../deploy/swarm/stack.yaml), updates only via
[`deploy/swarm/update.sh`](../deploy/swarm/update.sh) (dry run, backup, migration job `newsletter migrate`,
rolling, rollback), image `ghcr.io/magicalwig34653/newsletter-rs` (linux/amd64 and linux/arm64, tags
`sha-<short>` and `latest`). Database via `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`; secrets as Swarm secrets via
`DB_PASSWORD_FILE` and `NEWSLETTER_ENCRYPTION_KEY_FILE`.
Steps: [deploy guide, section Swarm](deploy-anleitung.md#swarm); values: [docs/BETRIEB.md](BETRIEB.md);
reasons: [docs/entscheidungen.md](entscheidungen.md).
Update only from v0.12.0; older installations first to v0.16.0 (the takeover of old `.env` values runs there). Lines
that the program no longer reads are named by `settings.sh --check` as a hint; “Alte Zeilen aufräumen” in the menu
(or `--cleanup`) removes them with a backup.

| Variable | Default | Meaning |
|---|---|---|
| `NEWSLETTER_ENCRYPTION_KEY_OLD`, `NEWSLETTER_ENCRYPTION_KEY_OLD_FILE` | – | Only when changing keys: the previous key ([deploy guide](deploy-anleitung.md#changing-the-key)) |
| `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`, `DB_PASSWORD_FILE` | –, `3306`, `newsletter`, `newsletter` | Database in separate parts (Swarm); with `DB_HOST`, `DATABASE_URL` is ignored. Without TLS |
| `DB_PASSWORD_SECRET`, `ENCRYPTION_KEY_SECRET`, `ENCRYPTION_KEY_OLD_SECRET` | `<STACK>_<purpose>` | Names of the Swarm secrets in `.env`; `settings.sh --secret-file` enters a new one for database password and key, `--rotate` keeps the previous key in `ENCRYPTION_KEY_OLD_SECRET` until rollout |
| `DATABASE_URL_FILE`, `NEWSLETTER_ENCRYPTION_KEY_FILE` | – | `DATABASE_URL` or the key for the secrets in the database from a file (Swarm secret); never both at the same time |
| `NEWSLETTER_SWARM_PORT` | `38090` | Host port of the app (routing mesh, like Todolino 38080); the server's TLS proxy forwards to `127.0.0.1:38090`. No external Docker network needed; block the port from outside |
| `NEWSLETTER_RELEASE_CHANNEL` | first installation `stable`, existing ones without the line `rolling` | Where `update.sh` gets the state from: `stable` = newest GitHub release, `rolling` = newest fully tested state of main |
| `NEWSLETTER_MIGRATE_ON_START` | `an` | `aus`: no migration at startup, `/ready` reports 503 until `newsletter migrate` has run (set in the stack) |

### Stack of program, MariaDB and Mailpit (Compose, one host without Swarm)

[`deploy/compose/compose.yaml`](../deploy/compose/compose.yaml) starts the program with a MariaDB (data
in the volume `db-daten`) and – **for testing only** – Mailpit, which catches all mails and delivers nothing.
All values come from `.env` in the project folder; the template [`.env.example`](../.env.example) contains only examples
and also applies to the Swarm.

```sh
cp .env.example .env                      # enter values; .env is in .gitignore
docker compose --env-file .env -f deploy/compose/compose.yaml up -d
docker compose --env-file .env -f deploy/compose/compose.yaml ps   # all services "healthy"?
```

For real operation remove the service `mailpit` and enter the deployment's outgoing mail server in the administration
under “Mailserver” (encryption STARTTLS or TLS with port 465); for testing enter server `mailpit`, port
`1025`, encryption “Keine” there. The program listens only on `127.0.0.1:${NEWSLETTER_PORT}`; outward
access goes through the reverse proxy (TLS).

Variables of the stack (in addition to the program variables under [Configuration](#configuration) and
[Sending](#sending), which the stack passes on to the program; the variables for the assistant are
under [Operation by the assistant](#operation-by-the-assistant-mcp)):

| Variable | Default | Meaning |
|---|---|---|
| `NEWSLETTER_IMAGE_TAG` | – (required) | Fixed tag (`sha-<short>` or `1.2.3`) of the image `ghcr.io/magicalwig34653/newsletter-rs` |
| `NEWSLETTER_PLATFORM` | `linux/amd64` | Platform of the server: `linux/amd64` or `linux/arm64` |
| `NEWSLETTER_PORT` | `8080` | Port on `127.0.0.1` for the reverse proxy |
| `MARIADB_DATABASE` / `MARIADB_USER` | `newsletter` | Database and user; `DATABASE_URL` is built from them |
| `MARIADB_PASSWORD` | – (required) | Password of the user; letters and digits only, since it is part of the URL |
| `MARIADB_ROOT_PASSWORD` | – (required) | Root password of the database |
| `MAILPIT_UI_PORT` | `8025` | Interface of Mailpit on `127.0.0.1` (test only) |
| `COMPOSE_PROJECT_NAME` | `newsletter` | Project name for Docker Compose (also determines the network name) |

Also required are `NEWSLETTER_PUBLIC_URL` and `NEWSLETTER_ENCRYPTION_KEY`; if a required value is missing,
`docker compose` aborts naming it.

### Reverse proxy and reader IP

Without further settings the program sees as reader IP the address of its peer – behind a proxy that is
the proxy's. So that rate limiting and proof of consent get the reader's real address:

1. The proxy sets `X-Forwarded-For` (Caddy does this by itself; nginx:
   `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;`).
2. The administration names under “Server” at “Zusätzliche Proxys” exactly the address from which the proxy's
   connections arrive at the program (private networks count as your own proxy anyway, then nothing needs to be
   entered). If the proxy runs on the server itself and connects to `127.0.0.1:${NEWSLETTER_PORT}`,
   this is usually the gateway of the Compose network, e.g. `172.18.0.1`:
   `docker network inspect <projekt>_default --format '{{(index .IPAM.Config 0).Gateway}}'`.
   If the proxy runs as a container in the same network, its address in that network. In the Swarm (proxy on
   `127.0.0.1:${NEWSLETTER_SWARM_PORT}`, routing mesh) it is the network `ingress`:
   `docker network inspect ingress --format '{{(index .IPAM.Config 0).Subnet}}'`.
3. Check: sign up once via the public address and look at the stored address –
   `SELECT signup_ip FROM contacts ORDER BY id DESC LIMIT 1;` must show your own public IP, not
   that of the proxy.

Rules and limits: see [Reader IP behind proxies](#reader-ip-behind-proxies).

### Backup and restore

All data is in the MariaDB (the program itself is stateless). Backup as a dump, during operation
and without locking the tables:

```sh
C() { docker compose --env-file .env -f deploy/compose/compose.yaml "$@"; }   # shorthand for the commands below
C exec -T db sh -c 'exec mariadb-dump --single-transaction -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE"' \
  | gzip > newsletter-$(date +%F).sql.gz
```

The backup contains personal data (addresses, IP addresses, consents): keep it encrypted and
outside the server, delete old states on a fixed schedule. The built-in backup
(`scripts/backup-db.sh`, also the daily one) keeps the last `NEWSLETTER_BACKUP_KEEP` states in `backups/`
(default 14; not in the
`.env.example`, change with `deploy/swarm/settings.sh --set NEWSLETTER_BACKUP_KEEP=7`). Restore (overwrites
the tables of the database):

```sh
C stop app
gunzip -c newsletter-2026-12-07.sql.gz \
  | C exec -T db sh -c 'exec mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE"'
C start app
```

Restore into a test stack regularly as a rehearsal.

### Update and rollback

1. Take a backup (see above) – it is the way back.
2. Enter the new tag in `NEWSLETTER_IMAGE_TAG` (use a fixed tag, not `latest`), then
   `C up -d app`. At startup the program applies new migrations from `migrations/` itself; several
   instances starting at the same time wait for each other.
3. Check: `C ps` shows `app` as `healthy`, `C logs app` shows no errors, the signup page loads.

Rollback: migrations only go forward, but they remove nothing the previous image needs. So
`deploy/compose/update.sh --rollback` (sets the old tag and `NEWSLETTER_MIGRATE_ON_START=aus`); the commands
`campaign`, `benutzer` and `import` then do not run
([deploy guide](deploy-anleitung.md#rollback-to-an-older-state)). With more than one customer
the script blocks a rollback to before the customer separation
([Rollback with several customers](deploy-anleitung.md#rollback-with-several-customers)).
The backup from step 1 only has to be restored if data is damaged.

### Building and accepting the image

```sh
make image                              # multi-arch build linux/amd64 + linux/arm64, without push (as in CI)
make image-lokal                        # build both platforms one after the other, load as newsletter-rs:abnahme
make smoke PLATFORM=linux/amd64         # smoke test per platform; SMOKE_LOG=datei.log saves the log
make smoke PLATFORM=linux/arm64
make smoke-swarm                        # Swarm stack with update.sh on a throwaway Swarm (Docker in Docker)
make image-aufraeumen                   # remove only your own images and your own builder
```

The program is always built on the machine's platform, for the other platform as a cross build
(without emulation, under which compiler and linker can crash). Acceptance evidence: [`docs/abnahme/`](abnahme/).

The smoke test starts the image with its own MariaDB and Mailpit (containers `newsletter-rs-smoke-*`) and
checks startup, migrations, `/healthz`, `newsletter healthcheck`, the signup up to the confirmation mail in
Mailpit and the confirmation up to the welcome mail. Afterwards it removes only its own containers.

## Development and tests

Requirements: Rust (stable), Node 24, Docker, PHP 8.2 or newer with curl (PHP library).

```sh
make test    # check and build the interface, cargo fmt/clippy, all Rust tests against an own MariaDB, PHP library
make e2e     # real E2E tests: program as a process, MariaDB, Mailpit, plus browser tests (Playwright)
make bilder  # screenshots of all page states to docs/bilder/stufe1/
make image   # build the container image for linux/amd64 and linux/arm64 (without push)
```

The scripts only start their own containers (prefix `newsletter-rs-`) and remove them again afterwards.
In tests, mails go exclusively to the test mail server Mailpit, addresses only under `example.test`.

Developing the interface locally: start the program on port 8080, then `cd frontend && npm run dev`.

The project page is the static folder `site/`; `.github/workflows/pages.yml` tests it with `node e2e/site.mjs`
(Chromium, Firefox, WebKit) and publishes it on push to `main`.

## License

AGPL-3.0-or-later, see [LICENSE](../LICENSE). The PHP library in `sdk/php` stays under MIT
([sdk/php/LICENSE](../sdk/php/LICENSE)). Versions up to 1.0.0 were released under MIT.

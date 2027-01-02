# PHP library: newsletter signup via the website's server

The reader fills in the newsletter form on the website; the website's server passes the signup on to the
newsletter system. The reader never sees the address of the newsletter system.

- **Key:** every request is signed with a shared key (HMAC-SHA256 over time and content).
- **Reader IP:** the reader's IP is sent along. The newsletter system rate-limits with it and stores it as
  proof of consent, not that of the website server.
- **Security check:** if Cloudflare Turnstile or the protection against automated signups is on for the form, the
  form shows its widget; the newsletter system checks the response itself. Without a check there is none of this.
- Then double opt-in: the reader gets a mail with a confirmation link.

PHP 8.2 or newer with `curl`, `json` and `mbstring`; no further dependencies.

## Setup

1. In the administration under “Domains & Website” → “Adresse in E-Mails” → way “Über Ihre Website (SDK)”, generate
   the key file. Turnstile belongs to the form: you enter Site Key and Secret Key of the widget under
   “Formulare” on the respective form (in Cloudflare under Turnstile at the widget). `submitForm` checks with the
   Secret Key of the form; `subscribe` does so if you pass the identifier of the form as the last parameter
   `form`, otherwise with the earlier key stored for the whole customer.
   An unknown or foreign identifier is rejected (no silent fallback). If you want to change the Secret Key for this
   call, you have to pass the identifier of the form and change its Secret Key.
2. Put the same key on the website's server into a file **outside** the web directory,
   readable only by the owner:

   ```sh
   install -m 600 /dev/null /path/outside/webroot/newsletter-key   # then write the key into it
   ```

3. Copy the folder `sdk/php/src` to the website's server (or via Composer, namespace `Newsletter\`).

## Usage

```php
<?php
require __DIR__ . '/newsletter-sdk/src/autoload.php';

use Newsletter\Client;
use Newsletter\Exception\NewsletterException;
use Newsletter\Key;

$client = new Client(
    'https://newsletter.example.org',
    Key::fromFile('/path/outside/webroot/newsletter-key'),
    // Only if there is an own reverse proxy in front of the website server that sets the reader IP:
    // trustedProxies: ['10.0.0.0/8'], proxyHeader: 'X-Real-IP',
);

try {
    $e = $client->subscribe(
        (string)($_POST['email'] ?? ''),
        isset($_POST['consent']),
        (string)($_POST['cf-turnstile-response'] ?? ''),   // only with Turnstile; otherwise ''
        source: 'website',
        honeypot: (string)($_POST['website'] ?? ''),   // hidden field; programs fill it in
        consentText: 'Ja, ich möchte den Newsletter der Beispielpraxis per E-Mail erhalten.',   // the sentence next to your box
    );
    if ($e->ok && $e->immediate) {
        // “Vielen Dank, Ihre Anmeldung ist eingegangen.” No confirmation is needed (see below).
    } elseif ($e->ok) {
        // “Danke! Bitte schauen Sie in Ihr Postfach.”
    } else {
        // show $e->message to the reader; $e->field names the field (email, consent, turnstile)
    }
} catch (NewsletterException $x) {
    error_log('Newsletter: ' . $x->getMessage());
    // “Die Anmeldung ist gerade nicht möglich. Bitte versuchen Sie es später noch einmal.”
}
```

If the newsletter has several lists, `newsletter:` selects one of them by its identifier (e.g. `newsletter: 'rezepte'`).
Without it the default newsletter applies as before. The newsletter system rejects an unknown or non-public
identifier (`RejectedException`, 404).

Without further settings the reader's IP comes from `$_SERVER['REMOTE_ADDR']`. A header such as `X-Forwarded-For`
only counts if `REMOTE_ADDR` is in `trustedProxies`; otherwise any reader could fake someone else's IP.
With `readerIp:` it can also be passed directly.

## Embedding a form from the administration

Under “Formulare” choose the connection “PHP-SDK”. The code dialog contains the complete file
`signup.php` for the public web folder of your website. The example loads the library from
`newsletter-sdk/src` next to the public folder and reads the website key from the
server environment (`NEWSLETTER_WEBSITE_KEY`).

In an existing PHP handler you can use the same call. The form ID is shown in the
code dialog. Pass along the consent text shown on your page:

```php
$result = $client->submitForm($formId, $email, $consent, $consentText, $answer, $honeypot);
```

`$answer` is the response of the form's security check; the file in the code dialog shows which form field it comes
from. If the form has no check, pass `''`.

`ok` indicates an accepted entry. `immediate` is true for a form without a confirmation mail.
For a rejected entry, `message` is the text for the person on the website. First set a test address in the
administration. As soon as the test entry is confirmed, you can unlock the
form for everyone. The embedded file stays the same.

## Tags

If an entry is to get a tag (e.g. for an offer), create a form with this tag in the administration under “Formulare”
and call `submitForm` as above. The entry signs up for the newsletter.
`preregister` no longer exists since 0192E472; older copies of the library that call it keep working.

## Without a confirmation mail

The confirmation mail can be switched off in the administration for the newsletter signup and per form (default on).
Then the entry is valid immediately, no mail goes out, and `$e->immediate` is `true`. In this case do not show a
notice that makes the inbox a condition.

`immediate` only describes this setting, never the address. Whoever unsubscribed or opted out earlier still gets
the confirmation mail and is only back after the click. A sentence such as “Haben Sie sich früher
abgemeldet, finden Sie eine E-Mail in Ihrem Postfach.” covers this.

## Results and errors

| Case | Result |
|---|---|
| Accepted (also: address already subscribed, honeypot filled) | `Result` with `ok = true` |
| Input wrong or Turnstile not passed | `ok = false`, `field` and `message` for the reader |
| Too many attempts, Turnstile or newsletter system currently disrupted | `ok = false`, `message` for the reader |
| Wrong key, server clock more than 5 minutes off, this way switched off in the newsletter system | `RejectedException` |
| Address, key or reader IP set up wrongly | `ConfigurationException` |
| Newsletter system unreachable | `TransportException` |

All exceptions inherit from `NewsletterException`.

## Consent text

Pass the sentence that stands next to the box on your page as `consentText` (at most 1000 characters). It is stored with
the sign-up as proof of consent. Calls without it keep working; the administration then shows „Wortlaut nicht
übermittelt“ at the contact.

## Protocol

`POST <address>/api/website/subscribe` with JSON
`{"email", "consent", "website", "source", "reader_ip", "turnstile"}` (plus optionally `"newsletter"`, `"form"` and `"consent_text"`) and
the headers `X-Newsletter-Time: <Unix seconds>` and `X-Newsletter-Signature: v1=<hex>`, where `<hex>` is HMAC-SHA256
with the key over `"v1\n<time>\n<content>"`.

Responses: `{"result": "accepted", "immediate": …}`, on rejection `{"error": …, "field": …}`.

**Migrating from 0.11.1 and older:** the newsletter system still accepts the earlier names (ways `anmelden` and
`interesse`, headers `X-Newsletter-Zeit`/`-Signatur`, responses as before), so an already embedded library keeps
working. If you copy the library again, adjust the calls: `anmelden` → `subscribe`, `Schluessel::ausDatei` → `Key::fromFile`, `sofort`/`feld`/`meldung` → `immediate`/`field`/`message`.

## Tests

```sh
php sdk/php/tests/client_test.php   # without network, part of make test
```

The E2E test `p_php_bibliothek_der_website_meldet_mit_schluessel_und_turnstile_an` (`make e2e`) calls the library
as a process against the running program.

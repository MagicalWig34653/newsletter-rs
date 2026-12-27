<h1 align="center">Newsletter</h1>

<p align="center">
  <b>Send newsletters from your own server.</b><br>
  Your readers' addresses stay in your database, not in someone else's cloud.
</p>

<p align="center">
  <a href="https://github.com/MagicalWig34653/newsletter-rs/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/MagicalWig34653/newsletter-rs?color=cf4400"></a>
  <a href="https://github.com/MagicalWig34653/newsletter-rs/actions/workflows/ci.yml"><img alt="Tests" src="https://github.com/MagicalWig34653/newsletter-rs/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="LICENSE"><img alt="AGPL-3.0 license" src="https://img.shields.io/badge/license-AGPL--3.0-555"></a>
</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="docs/HANDBUCH.md">Manual</a> ·
  <a href="CHANGELOG.md">Changelog (German)</a> ·
  <a href="README.de.md">Deutsch</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/bilder/readme/overview-dark.webp">
  <img alt="Overview with subscribers, sign-ups and the last mailing" src="docs/bilder/readme/overview-light.webp">
</picture>

## What it does

- **Sign-up done properly.** Double opt-in, a stored record of every consent, and one-click unsubscribe right in the mail app.
- **Many newsletters, one installation.** Each has its own readers, team, colour and sign-up page. Rights are set per person.
- **Forms for your website.** Set them up in the admin area and embed the code, or connect your site with the PHP library.
- **Writing without HTML.** Build mails from blocks, start from templates and reuse your pictures, or paste a finished mail.
- **Safe sending.** Every newsletter needs a test mail and the code printed in it before it goes out. Schedule, pause and resume.
- **Mail that arrives.** Bring your own SMTP server. SPF, DKIM, DMARC and MX records are shown ready to copy and checked live.
- **Moving from Mailchimp.** Upload the export files, look at the trial run, then import. No mail is sent.
- **Works with AI assistants.** Claude and other MCP clients can draft, test and report. Sending needs the code from your test mail.
- **Passkeys or passwords**, the latter with a second step. Light and dark, on phone and desktop.

> [!NOTE]
> The admin area and the reader pages are in German only for now.

<table>
  <tr>
    <td width="62%"><img alt="Mailings shown as envelopes with stamp and postmark" src="docs/bilder/readme/campaigns.webp"></td>
    <td width="38%"><img alt="Overview and drafts on a phone" src="docs/bilder/readme/phone.webp"></td>
  </tr>
</table>

<sub>All pictures show made-up test data.</sub>

## Quick start

You need a Linux server (amd64 or arm64) with Docker Compose and Bash 4.4 or newer, and a domain with HTTPS in front of
it.

```sh
git clone --depth 1 --single-branch -b deploy https://github.com/MagicalWig34653/newsletter-rs.git newsletter
cd newsletter
deploy/compose/setup.sh        # asks for the address and your e-mail, then starts everything
deploy/compose/healthcheck.sh  # shows state and version
```

It installs the latest release. Open the link that the setup prints, create your passkey, and add your mail server under
“Mailserver”. Until then no mail goes out. To try things out first, the setup includes a test mailbox (Mailpit) that
keeps every mail to itself; the [deployment guide](docs/deploy-anleitung.md) (German) shows how to connect it.

Running Docker Swarm? Use `deploy/swarm/setup.sh`. Every step, updates and the way back are in the
[deployment guide](docs/deploy-anleitung.md).

## Under the hood

One Rust program with the Svelte interface built in, plus MariaDB. The admin area loads no external scripts or fonts,
runs under a strict content security policy, and mail passwords and DKIM keys are encrypted in the database.

| | |
|---|---|
| **Image** | `ghcr.io/magicalwig34653/newsletter-rs` (amd64, arm64) |
| **Website library** | [`sdk/php`](sdk/php/README.md) |
| **Settings, routes, backup** | [Manual](docs/HANDBUCH.md) |

## Contributing

Bug reports and ideas are welcome in the [issues](https://github.com/MagicalWig34653/newsletter-rs/issues);
[CONTRIBUTING.md](CONTRIBUTING.md) says how to work on the code.

Please report security problems [privately](https://github.com/MagicalWig34653/newsletter-rs/security/advisories/new),
not in a public issue ([SECURITY.md](SECURITY.md)).

## License

[AGPL-3.0-or-later](LICENSE), except the PHP library in `sdk/php`, which stays under
[MIT](sdk/php/LICENSE). You may run, change and share it freely. If you offer a changed version to others, even only over
the network, you have to share your source code too. Versions up to 1.0.0 were released under MIT.

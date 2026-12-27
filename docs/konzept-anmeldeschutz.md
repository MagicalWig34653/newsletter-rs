# Short concept: protection against automated signups (Torwache as a module, card C613767C)

As of 20.12.2026. Based on Lino's requirements of 20.12. (15:51, 16:02, 21:39, 21:45) and the Torwache concept,
section 15 (“Ein Kern, zwei Betriebsarten”). This paper only describes how it is built into the newsletter system.

## Goal

In the settings, customers switch on a protection that turns away programs entering addresses in bulk. People hardly
notice it: before submitting, the browser solves a short computing task; there is no picture puzzle. The protection
replaces Cloudflare Turnstile, so that pages load faster and no data goes to Cloudflare.

## 1. Core with statistics (Torwache, package 6)

- The whole flow lives in the crate `verification`: task, solution, token, rate, IP lists, counting, statistics and the
  answers to the browser. The newsletter system calls it directly, without a second service and without second logic.
- Storage is handled by the host system through the `Store` interface: consume tokens exactly once, write and read
  numbers per hour and day. In the newsletter these are three tables (`signup_guard_settings`, `signup_guard_used`,
  `signup_guard_counts`).
- Statistics with history: per integration, accepted (switched-off routes included) and rejected (also without a token),
  14 days per hour, a good year per day. The core decides what is counted and how long it is kept.
- Same metrics as the attack insight in the form backend (card 74ECA104): “angenommen” and “abgewiesen” with a
  reason. When the form backend uses Torwache, the attack insight reads the rejected checks from the Torwache
  statistics and does not count them again.

## 2. Module in the newsletter

| Part | What | Where |
|---|---|---|
| Settings | card “Schutz vor automatischen Anmeldungen”: main switch, three routes, addresses of the website, save | Einstellungen |
| Statistics | per route the numbers of the last 30 days, bars per day, table “Zahlen je Tag”, empty and error states | the same card |
| Signup page | loads the widget only if the route is protected; without a solution the server rejects with a clear notice | `/anmelden` |
| Forms | the embed code uses our own widget instead of Turnstile as soon as the route is on | Formulare |
| MCP | `signup_protection` (read, summary per route) and `signup_protection_save` (change) | MCP |

Every function exists exactly once in the UI and once via MCP. By default the protection is off.

## 3. Switch per entry route

| Route | How it is recognised | On | Off |
|---|---|---|---|
| Signup page under the system address | request via the program's address | task required | signup goes through, is counted as accepted |
| Signup page under your domain | request via the customer's own domain | as above; without a configured domain “noch nicht eingerichtet” | as above |
| Forms on your website | embedded forms and signups that your website passes on with the PHP library (SDK); task only from the registered addresses | task required, copy the embed code again | previous way (Turnstile, if set up) |

Forms need at least one website address; without it the card does not save and says what is missing. Without an own
domain the domain switch is locked and shows “Noch nicht eingerichtet”.

**SDK (Lino's requirement “SDK if possible”):** signups via the PHP library (`subscribe`, `preregister`,
`submitForm`) come from the customer's website and therefore belong to the switch “Formulare auf Ihrer Website”. The
visitor's browser solves the task on the website, the website's server passes the answer on in the existing field;
nothing changes in the library. The route “Über Ihre Website (SDK)” under “Adresse in E-Mails” only serves the
links from the mails (confirm, unsubscribe, photos) and accepts no signups; there is nothing to protect there.

## View (pictures from the browser test)

- Off: `bilder/signup-protection/settings-off-desktop-light.png`
- Website address missing: `bilder/signup-protection/settings-website-missing-desktop-light.png`
- Switched on: `bilder/signup-protection/settings-on-desktop-dark.png`
- Signup page with solved check: `bilder/signup-protection/signup-page-solved-phone-dark.png`
- Statistics: `bilder/signup-protection/statistics-desktop-light.png`, `statistics-phone-dark.png`

All states exist for desktop and phone, light and dark (`make protection-images`).

## Open for Lino

- Remove Turnstile entirely once the websites have been switched over? Until then it stays for the PHP route and for
  forms where the protection is off.
- Websites of the practices (form backend): migration with a new address and key, changes as a diff for approval.

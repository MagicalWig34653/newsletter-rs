# Mailchimp import: tags and further columns (card BCFD0D25)

Internal concept, 20.12.2026. One path: `src/import.rs`, used by the page *Import*, `import_mailchimp` (MCP) and
`newsletter import mailchimp`.

## 1. Column selection

The data model knows per person: address, status, source, proof of consent (signed up/confirmed with time and
IP), unsubscribe time and tags. Only what has a target there is taken over.

| Column | Decision | Reason |
|---|---|---|
| `TAGS` | **take over** → tags of the customer | target exists, explicitly requested |
| `OPTIN_TIME/IP`, `CONFIRM_TIME/IP`, `UNSUB_TIME`, `CLEAN_TIME` | as before, new: **fill in empty values** | proof of consent |
| `First Name`, `Last Name` | no – suggestion | there is no name field and no salutation in the mails |
| Language | no | all texts are German, no field |
| `NOTES` | no – suggestion | no note field; free text can contain sensitive things (medical practice) |
| `MEMBER_RATING` | no | Mailchimp's own metric, without meaning here |
| `LAST_CHANGED` | no | change time in Mailchimp, no target, no proof |
| Interest groups, additional fields (merge fields) | no – suggestion | freely named columns, cannot be told apart reliably; additional fields do not exist |
| `LATITUDE`, `LONGITUDE`, `CC`, `REGION`, `TIMEZONE`, `GMTOFF`, `DSTOFF` | no | geo data, data minimisation |
| `LEID`, `EUID` | no | Mailchimp's internal numbers |

The dry run names both: the columns taken over with the number of persons and the columns not taken over by name.

**Suggestions (not part of this card):** first and last name only together with a salutation in the mails; a
note field per person; interest groups as tags with explicit column selection in the dry run.

## 2. Tags

- Cell content as from Mailchimp: `"Tag A","Tag B"` (also without quotation marks). Duplicates count once.
- Same name (case-insensitive) = existing tag of the customer, otherwise newly created (identifier from the
  name, confirmation mail on as for every new tag). Names over 100 characters or with control characters: not
  taken over, named in the dry run.
- **Source `import`** on the assignment, **no** entry in `tag_anmeldungen`: the person did not sign up for the tag
  here themselves. If they sign up themselves, it becomes `formular`.
- **A tag is a recipient filter** (card 5D74036B, Lino 20.12.): a send to a tag reaches everyone with
  this tag who has subscribed to the newsletter, whatever the source. Without a subscription (only pre-registered), as
  before only their own signup for the tag counts. The dry run says so.
- **Footer and unsubscribing:** whoever receives the mail only through the subscription sees the normal newsletter footer with
  „Abmelden“; the tag is not named. Whoever signed up themselves gets „Austragen“: it removes all tags
  of this mail through which it would reach the person (for subscribers also imported ones), the subscription stays.
- No migration: the rule is in the recipient selection, already imported assignments count immediately.
- An existing assignment stays unchanged (source, since when).
- **Switch nothing back on:** if there is already any row in `tag_anmeldungen` for person and tag (valid, open
  or withdrawn, via person or address), the import does not set the tag. Otherwise a manually removed
  but still valid signup would trigger tag mails again, or an unsubscription from the tag would be undone.
- **Unsubscribed and permanently excluded persons get no tags** (state after the import). As when assigning:
  „Wer den Newsletter abgemeldet hat, wird bei jedem Tag übersprungen“ (19.12.).
- **Rights as for assigning by hand** (tags belong to the whole customer): setting needs `kontakte.aendern`, creating
  additionally `newsletter.verwalten`, both for all newsletters. If the right is missing, the addresses are still
  imported and the dry run names the tags not taken over.
- **Consequence:** whoever already has the tag is skipped by „Tag setzen“ (no confirmation mail from the
  administration). For subscribers it is not needed either: the send reaches them through the subscription.
- **Display** on the person: „„…“ wurde aus Mailchimp übernommen.“; without a subscription it also says that a send to the
  tag does not reach the person.

## 3. Repeated import

- Status and consent as before: inactive ones never become active, a later yes here wins.
- Only missing tags and **empty** proof fields are filled in, and the latter only for persons with source
  `mailchimp-import` (proofs from elsewhere, for instance from the signup form, are not mixed with Mailchimp data).
  Existing values are never overwritten. The unsubscribe time only for persons who are inactive here.
- A manually set or imported tag (without any signup) that someone removed and that the export
  still names comes back with the next import.
- No mails.

## 4. Dry run

In addition to the previous figures: table **Tags** (name, „neu“, persons in the export, of which newly set), list
**Übernommene Angaben** (with number of persons), **Nicht übernommene Spalten**, number of **persons filled in** (tags or
proof new, status unchanged). Text (MCP, command line) and UI from the same report.

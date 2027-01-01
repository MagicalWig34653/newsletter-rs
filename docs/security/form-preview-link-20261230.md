# Security review: draft on the real page (30.12.2026)

Card 656D40E8, part 2, before the merge, by a reviewer who had the order, the concept and the code but not the author's
opinion. Reviewed: `671eb354..f122b15f`. Verdict: safe to merge; nothing high or medium. A draft never reached a visitor
without a valid link, nothing was sent or counted from a draft, and no sign-up got lost because of the preview. All findings
rated low were fixed before the merge; the tests stayed in the code (`security_review_link` in `tests/form_templates.rs`).

| Rating | Finding | Now |
|---|---|---|
| low | A link outlived the access of the person who made it | it needs their right to look each time it is used |
| low | A page address with many umlauts ended in an error and left a link behind | refused by its encoded length, no link |
| low | Somebody who may only look could use up the 50 links of the newsletter | ten per person, the oldest ends |
| low | The limit did not hold for requests at the same time | counted after storing; 60 at once leave ten |
| low | The right to look also chose the page others open next; the audit log did not name it | remembered from people who may change forms; form and page in the log |
| low | A deeply nested template could reserve kilometres of room on the website | at most 80 rem |
| low | The line above the page did not say that a second form there is real | it says so |
| info | Addresses without a token were rewritten slightly | only the old token is taken out |
| info | The token is in the address: logs and statistics of the website see it | accepted: one draft, an hour, read only; the website is the newsletter's own |
| info | A draft shows on the real domain without the passkey that publishing needs | accepted, it is the purpose; all checks of the HTML apply, and the line names it a draft |

Attacked without success: guessed, damaged, foreign and expired tokens; newsletter A against B; missing rights in the
administration and over MCP; sending from a draft by click, `submit()`, `requestSubmit()` and copies of the form; hostile text
in every field of all embed codes, including PHP; the codes of 1.2.0 beside the new script; caching.

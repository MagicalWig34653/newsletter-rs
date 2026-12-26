# HIG review of the administration (card FF25E07D, 22.12.2026)

Checked: administration pages on phone (390 × 844), tablet (820 × 1180) and desktop (1440 × 900), light and dark, empty,
full, loading and with an error; locally with Mailpit and `example.test`. Images are attached to the card, not in the repo.

## Findings by severity

### Medium, fixed
| No. | Page | Finding | Fix |
|---|---|---|---|
| M1 | all with a load error | Message „Das hat nicht geklappt.“ does not say what went wrong | „Das konnte nicht geladen werden.“ |
| M2 | Mein Konto | On a load error two boxes with a heading only | boxes then do not appear |
| M3 | all except editor, menu, dialogs (phone, tablet) | Buttons, fields, tabs 28–40 px high, also „Anderem Newsletter zuweisen“ (36 px) | at least 44 px for touch |
| M4 | Formulare (phone) | „Einbau und Test“ sticks out beyond the button (caused by the first version of M3) | button is again as wide as its label |
| M5 | Formulare (tablet) | Four buttons squeeze name and description into a narrow column, names break mid-word | buttons below the text (up to 1279 px) |
| M6 | Tags (tablet) | Assign button on three lines, rows about 130 px high | cards instead of table (up to 1023 px) |

### Small, fixed
| No. | Page | Finding | Fix |
|---|---|---|---|
| K1 | Empfänger | Without a single recipient it says „Keine Empfänger für diese Auswahl.“ | „Noch keine Empfänger.“ |
| K2 | One recipient (phone) | Address wraps in the middle of the domain | wrap before the @ |
| K3 | Entwürfe (phone), Vorlagen (all sizes) | Long subject cut off | fully visible |
| K4 | Protokoll | Abbreviation „S(“ for „Server (Befehlszeile)“ | letters only |

### Visible reworks, accepted by Lino and implemented on the phone (under 640 px) (23./24.12.)
| No. | Page | Finding | Rework |
|---|---|---|---|
| U1 | Formulare, Tags | „Anderem Newsletter zuweisen“ is on every row, on the phone 3–4 buttons per entry; on „Formulare“ there are four rows of buttons per card | move into „Bearbeiten“ |
| U2 | Personen & Rechte › Rollen (phone) | all checkboxes of all roles open, very long page | roles collapsed, expand per role |

U3 („Tags-Tabelle über die volle Breite“, tags table over the full width) is withdrawn: on the desktop (1440 px) the table is 880 of about 1095 px
wide, not half as wide; 880 px is the intended, tested maximum width.

### Only noted: editor (cards 7A0B5C05, BDCDE5EA)
- Toolbar (undo, redo, phone/desktop, views) 32 px high, spread over three lines on the phone.
- The same bar in „Mails an Leser“ (detail page): 44 px high due to the 44 px rule, but undo, redo, phone and
  desktop only 32 px wide. Not changed (editor).
- „Neuer Entwurf“ (phone, tablet): the tag list is before the editor and pushes it far down with many tags.

### Only noted: menu (card BB05585F, as of 23.12.)
- Structured into „Adressen“, „E-Mails“ and „Verwaltung“. Entries 40 px high; on the phone not all are visible
  without scrolling.

### Minor things without change
- Text links (address of the signup page, „Passwort vergessen?“) are small as finger targets.
- One recipient, one send, one person, one image under „Medien“: on a load error the page heading is missing.

### Side finding: jumps while loading (not fixed, also without these changes)
Phone 390 px with much test data: on „Empfänger“ the first card shifts by 32 px when the data arrives, in the
mail preview it is 20 px (limit of the jump check: 6 px).

## Re-check in the new look (card 68614D67, 24.12.)
M1–M6, K1, K2, K4, U1 and U2 still hold unchanged (browser test “HIG findings” in `e2e/layout.mjs`). K3 had returned for
the envelopes under “Entwürfe” and “Versände” (subject cut off after two lines): fixed, the envelope grows with it. The
points only noted above (editor, menu, text links, jumps while loading) are not part of this card.

Followed up from the acceptance: empty checkboxes were barely visible (1.43 : 1 light, 2.42 : 1 dark), the border now
follows the template (80 % grey, 1.5 px, at least 3 : 1). The disabled radio button in “Formular bearbeiten” had shrunk
to 2 px and now keeps its 13 px.

## Not checked
Dialogs and wizards (set up form, create person, invitation); the 44 px rule does not apply to them either.
Reader pages, real devices.

Re-checked on 23.12. without new findings: detail page of „Medien“, „Mails an Leser“ (list and detail) and Vorlagen with
content on all three sizes, light and dark, full and with a load error; Vorlagen and Medien also empty.

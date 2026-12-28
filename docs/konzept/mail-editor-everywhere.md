# Addendum to concept 6: one mail tool for system mails and confirmation pages too

Card 7B5355B7 (HITL 20.12. 21:39). As of 21.12.2026. Addendum to `draft-editor.md` (concept 6) and `signup-mails.md`
(signup mails). **What both concepts cover is already being built; this addendum only settles the two points missing
there.** The images are real views of the tool with invented example data.

Your wording (quoted as said, in German): „Der Mail Builder und HTML Editor und so können auch gebaut werden (für Bestätigungsseiten, System Mails und
Entwürfe etc).“

## In short

- **One tool, the same everywhere:** draft, signup mails, system mails and confirmation pages open the same editor
  with the bar *Gestalten · Text ändern · HTML · Vorschau*, undo and phone/desktop (figure N.1). There is no
  second editor and no second input for texts.
- **System mails to readers** (today fixed text in the program): „Neuer Abmelde-Link“ and **„Sie sind schon angemeldet“**
  (for whoever signs up again with an already confirmed address; with a tag additionally „Ab jetzt erhalten Sie auch
  Informationen zu …“; at most one per address and 24 hours, the form answers neutrally as for every signup,
  note by Lino 20.12. 21:47). They are on the same page as the signup mails, which is thereby called **„Mails an Leser“**,
  with the same steps test mail → Übernehmen and „Zurück auf Standard“.
- **Confirmation pages** (what readers see in the browser): „Bitte bestätigen“, „Anmeldung bestätigt“, „Abgemeldet“, „Link
  abgelaufen“. They are on the same page under **„Seiten“**, with *Gestalten* and *Text ändern*, **without HTML**
  (figure N.2). Instead of a test mail the step is called **Vorschau → Übernehmen**.
- **Mails of the administration** (invitation, login link, access, notices on locking and address change) stay fixed: they go to people who operate
  the administration, not to readers, and carry security links.

## Questions for you (one recommendation each)

1. **Pages without HTML?** Recommendation: yes. A page runs on the newsletter's address; free HTML could run
   scripts there or imitate forms. Blocks and „Text ändern“ are enough for text, image, button and notice.
2. **One menu item „Mails an Leser“** instead of „Anmelde-Mails“, with the sections *Anmeldung*, *Systemmails* and
   *Seiten*? Recommendation: yes. That way every mail and every page is found in one place.
3. **Leave the administration's mails fixed?** Recommendation: yes (see above). Only the greeting sentence could be changed; that is not worth
   a second rights path.

## What applies

| Place | Modes | Mandatory parts (fixed) | Steps | Level |
|---|---|---|---|---|
| Draft | Gestalten, Text ändern, HTML | footer with unsubscribe link | test mail → code → approval | per draft |
| Confirmation, welcome mail | Gestalten, Text ändern, HTML | confirm button, footer with legal notice | test mail → Übernehmen | per newsletter |
| Neuer Abmelde-Link | Gestalten, Text ändern, HTML | the respective link, footer | test mail → Übernehmen | per newsletter |
| Sie sind schon angemeldet | Gestalten, Text ändern, HTML | unsubscribe link, footer; sentence about the tag only if one was added | test mail → Übernehmen | per newsletter |
| Confirmation pages | Gestalten, Text ändern | frame with name and accent colour, links to legal notice and privacy policy | Vorschau → Übernehmen | per newsletter |

Placeholders as in the signup mails (`{{newsletter}}`, `{{customer}}`; plus `{{unsubscribe_link}}` as mandatory in the
mails „Neuer Abmelde-Link“ and „Sie sind schon angemeldet“, `{{tag}}` only in the second).

**Who builds what („Sie sind schon angemeldet“):** the signup logic (rework, card 3BAF0BDA) decides when the mail
goes out (confirmed address, throttle, neutral message), and calls exactly one function for it. Template, default text and
editing in the editor belong to the mail building kit. No second text elsewhere. A missing mandatory link blocks test mail and Übernehmen
as in figure A.4 of the signup mails.

## Images

| Light | Dark |
|---|---|
| ![Editor in the draft](../bilder/mail-editor-everywhere-concept/n1-hell.webp) | ![Editor in the draft](../bilder/mail-editor-everywhere-concept/n1-dunkel.webp) |

*Figure N.1 · The same editor in the draft, mode „Gestalten“, desktop. Check here: is this the editor you expect for
system mails and pages?*

| Light | Dark |
|---|---|
| ![Confirmation page in the editor](../bilder/mail-editor-everywhere-concept/n2-hell.webp) | ![Confirmation page in the editor](../bilder/mail-editor-everywhere-concept/n2-dunkel.webp) |

*Figure N.2 · The page „Bitte bestätigen“ in the same editor: only „Gestalten“, no „HTML“, frame of the page fixed. Check
here: is that enough for the pages after signup and unsubscription?*

## Technology, one sentence per point

- **One table:** system mails and pages become further kinds in the signup mails' table (`signup_mails`,
  column `kind`), with draft and applied version as there; no second table.
- **One building module:** mails and pages are built from `mail_blocks` (blocks → HTML and text); pages get the frame
  of the reader pages instead of the mail frame.
- **One editor:** `MailEditor.svelte`; the page only states which modes are allowed (pages: without „HTML“).
- **MCP:** the signup mail tools take the new kinds along; no new tool.

## Not included

- No own pages outside the signup and unsubscription path (that would be the form designer, card BEFB64DC).
- No change to the administration's mails.

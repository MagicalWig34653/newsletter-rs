# Concept: editing signup mails (confirmation, welcome, pre-registration)

Card DD603CB1 (HITL 20.12. 16:47). As of 20.12.2026. **Concept only, building happens after your yes.** All pictures are
sketches with invented example data in the look of the real administration.

Your question: “Für Newsletter noch: wann kann man die Opt in Formulare und die Bestätigungs/Willkommensmails bearbeiten?”

**What has changed since acceptance** (`docs/entscheidungen.md` is authoritative): there is only the newsletter level,
no pre-registration mail and no mail per tag. The menu item is called “Mails an Leser”. The sketches A.1–A.7 were not
taken into the repo; they are attached to the card as a PDF.

## In short

- **When:** the mails in two stages. Stage 1 (change text, HTML, preview, test mail, apply, default, welcome off)
  needs about **8 agent hours** and can come directly after the new draft tool (build cards draft A and B). Stage 2
  (design with blocks) needs about **4 agent hours** and follows the block builder (build card 11).
  Until the designer (card BEFB64DC, priority stays), the **forms** get only two small additions, about
  **2 agent hours**. The designer itself is estimated at **16–20 agent hours**; it gets its own concept.
- **What:** confirmation mail, welcome mail and pre-registration mail can be edited **per customer, per newsletter and per tag**:
  subject, text and HTML, with placeholders. Confirmation link, unsubscribe or withdraw link, imprint and privacy
  are **fixed** and cannot be removed.
- **How:** it is **the same tool as for the draft** (concept 6: design, change text, HTML, full screen,
  phone/desktop). Instead of “Versand”, “Diese Mail” is on the right; instead of test → code → approval it is **test mail →
  apply**. The preview is the mail as it goes out when sent.
- **Where:** a new menu item **“Anmelde-Mails”** under “Formulare”. The two fields for subject and text in the
  tag window are dropped; “Mail bearbeiten” there leads to it. So every mail exists exactly once.
- **Assistant (MCP):** can do the same; the draft tools also apply to signup mails.

## Questions for you (one recommendation each)

1. **Apply first, then valid:** changes save automatically, but apply to readers only after a
   test mail and “Übernehmen” (without a code, because nothing goes to many people at once). Recommendation: yes. Otherwise
   a person signing up at that moment would get a half-written mail.
2. **Placeholder “Name”** here means the name of the sender (customer or newsletter). The program does not know the
   person's name; the signup page does not ask for it. Recommendation: no field for the person's name (reasons in the
   section “Signup page until the designer”).
3. **Imprint link in the fixed footer of all reader mails**, also in the newsletter itself (today it is missing there). Without
   an entered imprint there is only a warning; sending stays possible. Recommendation: yes, one footer for all mails to
   readers.
4. **Two stages** (first text and HTML, then blocks). Recommendation: yes. That way the mails can be changed earlier and do
   not depend on the block builder.

## What exists today

| Mail | Today | Missing |
|---|---|---|
| Newsletter confirmation mail | fixed text in the program, only sender and newsletter name change; can be switched off per form | own subject and text, HTML, preview, test |
| Welcome mail | fixed text, “Thema” from the settings; always goes out on confirmation | own text, switching off |
| Pre-registration mail per tag | subject and text (text only, up to 2,000 characters) in the tag window, placeholders `{{tag}}` and `{{kunde}}` | HTML, preview, test, default per customer |
| Signup page | heading, introduction, button, topic each up to 200 characters, accent colour, links to privacy and imprint; sentence next to the checkbox fixed | longer introduction; the fixed sentence is not visible in the administration |

Today all three mails go out as plain text only. Afterwards they get HTML and a text version like the newsletter.

## Overview “Anmelde-Mails”

- **Three levels**, from general to specific:
  - **Customer** applies to all their newsletters.
  - **Newsletter:** an own version only exists if the customer has several newsletters; otherwise this section
    is omitted.
  - **Tag:** “Standard für alle Tags”, plus an own version per tag.
  - Without an own version the next more general one applies. At the very top is the program's default.
- **Rows:** each row shows subject, state (“angepasst”, “aus”, “noch nicht übernommen”) with person and date, and
  “Bearbeiten”. “Eigene Fassung” creates a copy of the currently applying mail.
- **Whether a confirmation mail goes out at all** stays set per form as today (settings, forms,
  tag window). That is a property of the signup route, not of the text. There is no second switch.
- **Rights:** as today for tags and signup page. With `newsletter.verwalten` you can view and change. Without this
  right the menu item is missing.

## Editing the confirmation mail

- **Head:** name of the mail, save state, scope. On the right are the steps **test mail → apply** with
  the respective next button, like the bar in the draft.
- **Middle:** the mail in the customer's design (accent colour, sender). Placeholders appear as blue chips.
- **Mandatory parts:**
  - The confirm button can be moved and relabelled. Instead of “Löschen” its bar shows a lock.
    The program sets the link per person.
  - The footer is fixed: it says why the mail arrives and has links to imprint and privacy. The
    pre-registration mail additionally gets “Austragen”, the welcome mail “Abmelden”.
- **On the right “Diese Mail”:**
  - Scope, placeholders to insert and the list of fixed parts.
  - Sender, spam assessment and text version as in the draft.
  - “Zurück auf Standard”.
- **Blocks:** the same as in the draft. “Zwei Spalten” is missing because it is of no use for a short mail.

**Placeholders.** In the UI they appear as chips; in the HTML they are in double curly braces.

| Chip | In the HTML | Becomes |
|---|---|---|
| Absender | `{{customer}}` | sender name of the newsletter, otherwise name of the customer |
| Newsletter | `{{newsletter}}` | name of the newsletter |
| Tag | `{{tag}}` | name of the tag (pre-registration mail only) |
| Gültigkeit | `{{valid_days}}` | “7 Tage” (validity of the confirmation link) |
| Thema | `{{topic}}` | “Thema” from the settings (welcome mail only) |
| Link | `{{confirm_link}}` | confirmation link; mandatory in confirmation and pre-registration mail |

An unknown placeholder is rejected on saving; the message names the possible ones. Stored texts with
`{{kunde}}` are rewritten once to `{{customer}}` on update.

## Welcome mail, test mail and applying

- **Switching off:** the switch “Willkommens-Mail verschicken” is at the top of “Diese Mail”. It takes effect immediately, even without
  a test mail, because no mail is created. It can be set per customer and per newsletter (picture A.1, “Konzerte”).
- **Test mail to me:**
  - The test mail goes to the address of the signed-in person and shows exactly the mail as readers would get it, with
    example values.
  - The links in it lead to a page “Das war eine Test-Mail” and sign nobody up or off.
- **Apply** is only possible after a test mail of the current state. After that the new version applies to all
  following signups.
  - Mails already sent stay as they are.
  - For anyone who still has an open confirmation link, the link remains valid.
- **Versions:** as in the draft, the last 30 applied versions remain under “Frühere Fassungen”.

## HTML and missing mandatory parts

- If the placeholder for the confirmation link is missing in the HTML, test mail and apply are locked. The message shows
  what the link has to look like. Until then the previously applied version stays in effect.
- The program always sets the fixed footer below the HTML itself. In the code field it is only visible as a note and cannot
  be removed there.
- As in the draft: whoever changes a block builder mail in the HTML turns it into pasted HTML. The page asks first.

## Back to default

- Takes effect immediately, after the confirmation prompt. The default is checked; no test mail is needed for it.
- The previous version remains under “Frühere Fassungen”.
- Own versions of more specific levels (a newsletter, a tag) remain. The prompt names them.

## Tag window

- The fields “Betreff” and “Text der Bestätigungs-Mail” are dropped.
- The update takes over existing texts as the tag's own version, without changing the wording. After the update
  the mail therefore looks the same, only with an HTML version and fixed footer.
- The form dialog (Formulare) shows the same row with “Mail bearbeiten”.

## Signup page until the designer

Until the designer (BEFB64DC, priority unchanged), the signup page needs only two small additions:

1. **Introduction up to 1,000 characters with paragraphs** (today 200). Then a sentence about the content and a sentence about
   privacy fit in.
2. **Show the sentence next to the checkbox in the settings**, with version and date, read-only. Today it is only
   on the page itself.

**Deliberately not brought forward:**
- **An own sentence next to the checkbox.** It is the proof of consent; a changeable sentence needs
  version management, and that belongs to the designer.
- **A field “Name”.** The confirmation mail goes to a not yet verified address. With a name field anyone could
  write arbitrary text into a mail to strangers' addresses. Also: only as much data as necessary.
- **Further fields, own design and several forms per newsletter:** belong to the designer.

## States

| State | Behaviour |
|---|---|
| Default, never adapted | row “Vorgabe des Programms”; “Bearbeiten” opens the default, the first change creates the own version |
| Changed, not applied | row and head: “Änderung … noch nicht übernommen”; readers still get the applied version |
| Mandatory part missing (HTML only) | red message with fix, test mail and apply locked |
| Unknown placeholder | message at the text with the possible placeholders; nothing is saved until it is corrected |
| Imprint not entered | notice in “Diese Mail” with link to the settings; footer without the link, sending possible |
| Welcome mail off | row “aus”; in the editor the text stays changeable, notice “wird nicht verschickt” |
| Confirmation mail off in the form | mail stays editable; notice “Diese Mail geht gerade bei keinem Formular raus” with link |
| No tags | section “Vormerkungen” shows only “Standard für alle Tags” and the sentence “Tags legen Sie unter Tags an” |
| Loading | placeholders in the shape of the rows, or of head, bar and mail |
| Not saved | as in the draft (concept 6, picture 6.6): change remains, test mail and apply locked |
| Changed at the same time | as in the draft: name and time, “Neu laden” or “Meine Fassung behalten” |
| Phone | one column, bar Gestalten · Text · HTML · Vorschau, “Diese Mail” below the mail (picture A.2 phone) |

## Assistant and MCP

Every function exists once in the UI and once in MCP. Where the draft tool already has an MCP tool,
it also applies to signup mails. There is no second one.

| Tool | New or extended | What |
|---|---|---|
| `signup_mails` | new | list as in picture A.1: kind, level, state, on/off, subject |
| `draft_read`, `draft_text_replace`, `entwurf_speichern` (`blocks`/`html`) | extended | instead of a draft identifier also take a signup mail (`signup_mail: {kind, newsletter?, tag?}`); saving only creates the state that still has to be applied |
| `signup_mail_test` | new | test mail to the address of the signed-in person |
| `signup_mail_publish` | new | apply; only after a test mail of the current state |
| `signup_mail_reset` | new | back to default, requires `confirm` |
| `signup_mail_welcome` | new | welcome mail on/off per customer or newsletter |
| `tag_speichern` | changed | no longer takes mail subject and text; old calls with them get a message with the new way |

Rights: as with tags, the assistant needs `assistent.versenden` **and** `newsletter.verwalten`.

## Technology in one sentence per point

- **Storage:**
  - New table `signup_mail_templates` with customer, optionally newsletter or tag, kind (`confirm`, `welcome`,
    `preregistration_confirm`), subject, blocks or HTML, text version, on/off as well as applied and open
    state.
  - The versions are in the same version table as for the draft.
  - The migration only adds. `tags.mail_betreff` and `tags.mail_text` are copied and stay for the way
    back.
- **One place to build:**
  - `signup_mail` produces preview, test mail and real mail from the same function.
  - It replaces `confirm_mail`, `welcome_mail` and `vormerk_mail` in `src/mailer.rs`. The previous texts become
    the program's defaults. So no dead path remains.
  - HTML and text version are produced via `mail_blocks` from concept 6.
- **Fixed footer:**
  - One function for all reader mails, structured like `reader_footer` today.
  - It contains the reason, unsubscribe or withdraw and the links to imprint and privacy.
  - `List-Unsubscribe` stays where it is today.
- **Test links:** test mails carry their own token, which only the page “Das war eine Test-Mail” accepts.
- **Tests:**
  - E2E against Mailpit per kind and level: the changed mail arrives, mandatory links are contained and work.
  - The test mail signs nobody up.
  - With “welcome off” no mail goes out.
  - “Zurück auf Standard” works.
  - Browser test for pictures A.1–A.7, light and dark, phone and desktop.

## Build effort and order

| Stage | Content | Agent hours | Depends on |
|---|---|---|---|
| 1 | table, one function for all three mails including defaults, fixed footer with imprint, page “Anmelde-Mails”, change text and HTML, preview, test mail, apply, back to default, welcome off, tag window, MCP, E2E | approx. 8 | draft A and B (build cards 2 and 5) |
| 2 | design with blocks, confirm button as a fixed block, defaults as blocks | approx. 4 | block builder (build card 11) |
| F | signup page: introduction up to 1,000 characters, sentence next to the checkbox visible | approx. 2 | nothing, any time |
| G | form designer (BEFB64DC): own fields, own consent sentence with versions, design | approx. 16–20, own concept | stage 2 |

**Total build effort** in agent hours:

- Signup mails: about **12** (8 + 4).
- Small form additions: about **2**.
- Form designer: about **16–20**.

When this is finished depends on the slots. Stage F can run immediately. Stage 1 follows about one working day after draft
A and B. Stage 2 follows about half a day after the block builder.

## Not included

- No mail to readers without the fixed footer, no confirmation mail that can be switched off this way (that stays per form).
- The mail “new unsubscribe link on request” stays fixed; it is a pure security mail.
- No open or click counting, no placeholders with personal data.

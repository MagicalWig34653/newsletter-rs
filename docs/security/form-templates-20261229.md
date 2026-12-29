# Security review: HTML of the sign-up forms (29.12.2026)

Card 656D40E8, before the merge, by a reviewer who had the order, the concept and the code but not the author's opinion.
Reviewed: `246ba313..6e9f6d17`. Every finding came with a failing test or a measurement in Chromium; the tests stayed in the
code (modules `security_review` in `src/form_html.rs`, `src/form_look.rs`, `src/form_templates.rs`).

What the feature must refuse on the server held from the start: scripts, event attributes, `javascript:` addresses, embedded
pages, foreign form targets and fetching from internal addresses (about 35 smuggling inputs, 4,000 random ones, 22 internal
addresses in several spellings).

| Rating | Finding | Now |
|---|---|---|
| high | A deeply nested page or draft ended the program | the reader keeps at most 256 open elements |
| high | The fields from the system stood in no form, or in a form of the website | the script creates a form of its own |
| medium | Allowed styles could cover the website with a link | `contain: paint` on the form, browser test |
| medium | Reading a hostile page took quadratic time | linear through the limit; ten requests a minute per person |
| medium | CSS of the website could become markup in the preview | masked last; the frame is sandboxed |
| low | A field with the class of the bot check, an attribute written twice, the message line in the consent | refused |
| low | The consent could be made invisible with a style | colours and font size refused there, no transparent text |
| low | Four special networks counted as public | internal, also for mail servers |
| low | Publishing was not tied to what the person saw; a second editor of a draft was not logged | `revision` required; logged |
| low | Two public routes had no limit | limited per address |
| info | A comment could hide a foreign placeholder; reserved classes in capitals | refused |
| info | The assistant read the website's CSS with the preview | left out |
| info | Long HTML did not fit into a request; a request without HTML emptied the draft | larger limit; refused |

Known and accepted:

- The CSS of the website itself can hide the consent or restyle the form.
- The script comes from the newsletter system and runs on the website (question A5 of the concept).
- The privacy address of the newsletter may be `http://`, as in the code before.
- Texts of a form go to the website as text; a website whose own framework evaluates `{{…}}` in its pages would do so here too.
- Who knows the identifier of a form gets its fields, also while it is in test. It stands on websites anyway.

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
| low | The consent could be made invisible with a style | no transparent text; styles there limited, see second round |
| low | Four special networks counted as public | internal, also for mail servers |
| low | Publishing was not tied to what the person saw; a second editor of a draft was not logged | `revision` required; logged |
| low | Two public routes had no limit | limited per address |
| info | A comment could hide a foreign placeholder; reserved classes in capitals | refused |
| info | The assistant read the website's CSS with the preview | left out |
| info | Long HTML did not fit into a request; a request without HTML emptied the draft | larger limit; refused |

## Second round

The same reviewer checked the fixes (`5e45bc5e`) and tried again as an attacker. Scripts, foreign targets, internal fetches
and publishing without the right held. Open at that point, and what became of it:

| Rating | Finding | Now |
|---|---|---|
| high | `url(a)` was written out with the address of the style file, which the website chooses: kilobytes became gigabytes | stops at the size limit; addresses over 2,000 characters are not fetched |
| medium | Styles around the consent could hide it, spacing could push it over the edge of the form | harder, not impossible: around and in the consent only borders, spacing (240 px in all) and arrangement in a column; the consent lies on top; see third round |
| low | The assistant loaded the look of a website without a limit | one limit per person for administration and assistant |
| low | Allowed widths make the form 2,000 px wide where the website sizes a column by its content | accepted, see below |
| info | An empty heading or an unused place of the bot check brought two braces side by side | refused |
| info | Two people with the same name give one line in the audit log when one takes over the draft of the other | accepted |

## Third round

The reviewer checked `6cd68157`. Memory, the limits and the address rules held. Open was the consent: a box as wide as its
content, a second `flex-direction` and invisible characters before the sentence still pushed it out of the form. Now such
boxes are refused, the last value counts, and the sentence comes before any other text in its label.

As proof of what people saw, every published version is kept until its form is deleted; the sentence itself stays with each
sign-up. Pushing the sentence out worked once more in the fourth round (other order on the screen than in the source); since
then a label with other text besides the sentence takes no arrangement at all. The reviewer's verdict on `b30f94a2`: safe to
merge, the point below was still open then.

## Administration and last fix

A second reviewer, who had built none of it, checked the editor in the administration and the last fix (`7dce9c9c`). The
frame of the preview, the rights, the stale state and the typed text held. Found, and what became of it:

| Rating | Finding | Now |
|---|---|---|
| medium | `align-items`, `align-content` around the consent or `align-self` on it, next to a very long word, pushed the sentence over the left edge | refused there; long words in the consent break (not enough, see below) |
| low | Two saves within the same moment: the editor could take over the state of the other person and publish their text | counts as a conflict; nothing can be published until the new state is loaded |
| low | Going back to the newsletter's template in the form dialog took effect although the form itself was refused | only after the form is stored |
| info | An editor left by the browser's back button kept trying to save | one last try |
| info | “Eigene Vorlage” said nothing about having to publish it | the hint says so |

A third reviewer checked these fixes (`a3840049`). The three about the editor and the form dialog held. The first did not:

| Rating | Finding | Now |
|---|---|---|
| medium | A fieldset, `max-content`, `flex-wrap`, `flex-basis` or `width:100%` with a margin made the box of the consent wider than the form, so a part of the sentence was cut off | the list of refused styles is now a list of allowed ones; nothing around the consent may take its width from its content |
| medium | Spacing for both sides (`margin-inline`, one value for `padding`) counted once | counts for both sides |

A fourth reviewer checked that list (`5fe44235`). The styles held, the elements did not:

| Rating | Finding | Now |
|---|---|---|
| high | `<hr>` and empty `<fieldset>` in a flexible row in the label took the whole width; the sentence was outside of the form | only the box and elements for text in the label |
| high | A `<fieldset>` in the label around the sentence grew with its content | same |
| high | Border and spacing a `<fieldset>` has without any style did not count | counts as 48 px each |
| low | `flex:1` on the text was refused; the documentation claimed more than the code did | allowed; corrected |

A fifth reviewer (`4df666ea`) found the borders:

| Rating | Finding | Now |
|---|---|---|
| high | A border with a colour like `rgb(0 0 0)` counted as no width; with many empty elements in a row the sentence was outside of the form | borders are read word by word and refused when a part is not known; at most one empty element in the label |
| medium | The same around the label left one letter per line | same, and spacing and borders take 160 px in all instead of 240 |
| medium | Hundreds of `<br>` or empty elements put the sentence far below its box | at most five `<br>` and one empty element |
| info | `<h6>` around the label makes the sentence small | the label stands in no heading |

A sixth reviewer (`e33d1e90`) found more of the same kind:

| Rating | Finding | Now |
|---|---|---|
| high | A sign that turns the direction of the text, before the label, reversed the sentence | the label has a text direction of its own |
| high | `margin:auto` in a flexible column made the wrapper as wide as its widest content | no `auto` and no `display` around the label |
| high | `max-width:8.4em`, or 200 px with spacing, left one letter per line | only px, from 320 |
| high | A tall element on the same line split the sentence | the label has a line of its own |
| medium | Signs nobody sees between the sentence and the box | the two are neighbours |
| low | `margin-right:auto` on the box; `dir` around or on the label | no `style` and no `dir` on the label and in it, no `dir` around it |

Every style allowed at the consent had opened another way. So the principle changed: **the label and what stands in it carry
no style at all**, around it stands a plain block, and the system sets the rest.

A seventh reviewer (`c9a028a5`) confirmed that and found one hole in what is left around the label:

| Rating | Finding | Now |
|---|---|---|
| high | `border:inherit`, nested, took the width of the parent each time but counted 5 px; the sentence was outside of the form or had one letter per line | `inherit`, `initial`, `unset` and `revert` are refused in a border |
| low | Spacing up and down counted although the message speaks of left and right | only left and right count |

An eighth reviewer (`67ef1a2a`) found no spelling left where the check counts less than the browser takes, and rated the
state safe to merge. One finding, rated low: thick borders with a large `border-radius` reached into the box and covered up to
20 of 69 letters. `border-radius` is refused around the label now.

Templates put together at random and accepted by the check were then laid out: every second letter of the sentence inside
the form, in order, without a gap, at most 25 lines, at most 200 px from its box, and the line of the consent no more than
165 px narrower than the form, or than a `max-width` of 320 px. Of 12000 templates (nested up to 16 levels) 6000 were laid out in Chromium at
300 px, 3000 in WebKit at 300 px and Chromium at 390 px, 3000 in Firefox at 300 and 1000 px, partly where the website makes
the form a flexible column. All passed; the reviewers' templates, laid out under the old rules, did not. This is a sample,
no proof.

**Accepted by the owner of the project (29.12.2026):** a class of the website (`sr-only`) or an area in the colour of the text
can still hide the sentence. Rules for styles cannot prevent that. Only people with the right can do it, and whoever looks
after the website could do it there anyway.

Found after that decision and not part of it (info): many stacked accents on characters below the label reach up over the
sentence. It was striped but readable in Chromium and WebKit.

Known and accepted:

- The CSS of the website itself can restyle the form; the HTML can name its classes (hiding the consent: see above).
- Where the website places the form in a grid, or in a flexible column or an absolutely placed box that takes its width from
  its content, a very wide element in the form makes all of it wider, and the consent with it. Where the website makes the
  label flexible, more text in it takes room from the sentence.
  Changing the HTML needs its own right, a passkey to publish, and is logged.
- The script comes from the newsletter system and runs on the website (question A5 of the concept).
- The privacy address of the newsletter may be `http://`, as in the code before.
- Texts of a form go to the website as text; a website whose own framework evaluates `{{…}}` in its pages would do so here too.
- Who knows the identifier of a form gets its fields, also while it is in test. It stands on websites anyway.

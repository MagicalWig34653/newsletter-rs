# HTML of the sign-up forms

One HTML template per newsletter; a form may have its own HTML instead. The website holds two lines of code and asks
the program for the fields, so a change shows there without embedding the code again (card 656D40E8).

Code: `src/form_html.rs` (check and render), `src/form_templates.rs` (drafts, versions, publishing, preview),
`src/form_templates/preview_link.rs` (draft on the real page), `src/form_look.rs` (styles of the website for the
preview), `src/form_script.js` (browser part),
`src/verwaltung/form_templates.rs` (administration), `src/mcp/form_templates.rs` (assistant),
`migrations/0103_form_templates.sql` and `0104_form_preview_links.sql` (storage).

## Placeholders

| Placeholder | Comes from | Where it may stand |
|---|---|---|
| `{{heading}}` | form | text |
| `{{button_label}}` | form, else “Anmelden” | text |
| `{{consent_text}}` | form, else the sentence of the program; stored with each sign-up | text |
| `{{privacy_url}}` | form, else newsletter | only as the whole `href` of a link |

`<div class="nl-check"></div>` marks the place of the bot check; without it the check stands before the button.
A link to the privacy page and a heading vanish when nothing is entered for them. Values are always text, never markup.
At most 20,000 characters. What is allowed is decided by the lists in `form_html.rs`: everything else is refused with a
sentence and a line number.

## Rules

- The HTML is stored as typed and checked every time it is previewed, published or delivered. The result of the check is
  a tree of names, attributes and styles; HTML as typed never reaches a page.
- The script puts the fields into a `<form>` of its own with `contain: paint` (`form_html::FORM_STYLE`): nothing in the form
  is painted or clickable outside of it, whatever its styles or the classes of the website say.
- The label of the consent and what stands in it carry no `style` and no `dir`; a class and the CSS of the website arrange
  them. In it stand only the box and elements for text (`form_html::CONSENT_TEXT`), at most one of them empty (for a drawn
  box) and at most five `<br>`. The box and `{{consent_text}}` are neighbours and come before any other text.
- Around the label `style` may only set what a plain block needs (`form_html::room`): borders and spacing, on the left and
  the right 160 px in all, `text-align`, and `max-width` from 320 px. No `auto`, no `inherit`, no `border-radius`, no `display`,
  no `dir`; spacing in it comes off the `max-width`. Lists (40 px) and a
  `<fieldset>` (48 px) count without any style. The label stands in no heading and no `<legend>`.
- The system puts the label on a line of its own (`<span style="display:block">` around it), on top of everything else and
  in its own text direction, and lets long words in it break. A `<fieldset>` around it gets `min-width:0`.
- All of this makes hiding the sentence harder, it does not prevent it: classes of the website and areas in the colour of
  the text can still do it.
- Delivery falls back when the check fails: own HTML of the form, template of the newsletter, shipped template.
- A form has `field_source`: `website` (as before, the fields stand in the page) or `system` (the page asks for them).
  Existing forms stay on `website`; their code does not change. PHP forms have no HTML here.
- Looking and previewing need `kontakte.lesen`, changing `forms.edit_html`. Publishing and going back to the newsletter's
  template ask for the passkey again; over MCP they need `confirm: true`. Both need the `revision` the person saw.
- Every published version stays stored as proof of what people saw, until the form is deleted; the last 30 are offered for
  going back. Restoring makes a draft.

## Administration

`{target}` is `newsletter` or the number of a form. Every changing call answers with the state below.

| Call | Body | Does |
|---|---|---|
| `GET /admin/api/form-templates/{target}` | – | state |
| `POST /admin/api/form-templates/{target}` | `html`, `revision` | saves the draft, also with mistakes |
| `POST …/{target}/preview` | `html`, `state` (`empty`, `error`, `sent`) | `{url, problems}`; `url` is a page for a frame (`sandbox="allow-same-origin"`), without scripts |
| `POST …/{target}/discard` | `revision` | drops the draft |
| `POST …/{target}/publish` | `revision` (required) | draft to the websites (asks for the passkey) |
| `POST …/{target}/restore` | `version`, `revision` | version becomes the draft |
| `POST …/{target}/use-newsletter` | `revision` (required) | form uses the newsletter's template again (asks for the passkey) |
| `POST …/{target}/preview-link` | `form` (which form, for the newsletter's template), `url` (without it the last page) | `{url, expires_at}`: the draft on the real page |
| `POST /admin/api/form-look` | `url` | reads the styles of a page of the newsletter's website: `{page_url, host, missing}` |

State:

```json
{
  "form": {"id": 7, "name": "Startseite", "effect": "changes", "embedded": true, "page": "https://www.example.test/"},
  "html": "…", "has_draft": true, "draft_saved_at": "2026-12-29T14:00:00", "draft_saved_by": "…",
  "published": true, "published_at": "…", "published_by": "…", "own_in_use": true,
  "revision": "…",
  "problems": [{"line": 3, "text": "…"}],
  "versions": [{"id": 1, "published_at": null, "published_by": null}],
  "forms": [{"id": 7, "name": "Startseite", "effect": "own_template", "embedded": true, "page": null}],
  "look": {"page_url": "https://www.example.test/", "host": "www.example.test", "missing": []},
  "hosts": ["www.example.test"]
}
```

`form` is `null` for the newsletter's template, `look` until one was loaded. `published_at: null` in a version is the
shipped template. Times are UTC. `effect` says what publishing the newsletter's template means for a form: `changes`,
`not_embedded` (the two lines are not on the website yet), `on_website` (its fields stand there), `own_template`. `embedded`: a page with the two lines has asked for the fields, so a
preview link works; `page` is the address of the last preview link.

Refusals: 422 `{fehler, field: "html", problems}` or `{fehler, field: "url"}`; 409 `{fehler, conflict: true}` when
someone else changed it since `revision`, or it is missing where required; 409 `{fehler}` when the step does not fit; 403 without the right.

The forms themselves (`/admin/api/ways`) additionally take and return `field_source`, `heading`, `button_label` and
`consent_text`; they also return `embed_seen_at` and `own_template`.

## The draft on the real page

`preview-link` returns the address of a page of the newsletter's website with `nl-preview={token}`. For an hour that page
shows the draft to whoever opens the link; every other visitor sees what is published.

- The link needs `kontakte.lesen`, a page on a website entered under “Schutz vor Bots”, a form whose two lines have been seen
  on a website, and a draft without mistakes. It always shows the draft as it is when the page loads.
- Only the hash of the token is stored. Expired links are deleted with the next new one; a person has at most ten open
  links per newsletter, a further one ends the oldest. A link also ends when its maker is locked or may no longer look.
- `page` is remembered only from people with `forms.edit_html`. The audit log names form and page, never the token.
- The token stands in the address of the page, so the website's own logs and statistics see it. It shows one draft for an
  hour at most and changes nothing.
- The script passes the token on as `GET /embed/forms/{public id}?preview={token}`. The answer then also has
  `preview: {"state": …}`: `draft` (with `until`), `no_draft`, `invalid`, `other` (the link belongs to another form) or
  `expired`. In every state but `draft` the parts are the published ones, and the form works as usual.
- In state `draft` the form has no address to send to and no bot check. The button only says that nothing was sent.
  A line above the page says what is shown and until when, and that another form on the page is a real one.

## Websites

- `<div data-newsletter-form="{public id}">…</div><script src="https://…/embed/v1.js" async></script>`. What stands in the
  `div` is shown until the form is there and stays when it cannot be loaded.
- `GET /embed/forms/{public id}` → `{"parts": […]}`, readable from every website. A part is a text or
  `[name, [[attribute, value], …], [[style, value], …], [parts]]`. The script builds the elements one by one; nothing is
  interpreted as HTML. The first request from a website sets `embed_seen_at`.
- The `div` keeps the room the form will need, for a phone and for a computer (`form_html::height`, an estimate, at most 80 rem), so the page
  does not jump.
- “Felder auf der Website” (`field_source: website`): the fields stand in the page, the script line sends them. The
  identifier stands once in the code, in `action`. Codes of earlier versions keep working; `e2e/fixtures/embed-1.2.0-*`
  holds them as 1.2.0 gave them out, and `e2e/form-snippet.mjs` signs up with them.
- `install_instructions` says where the code goes, `install_note` what else is good to know (releasing the script, classes).

## Assistant (MCP)

`form_template`, `form_template_save`, `form_template_discard`, `form_template_publish`, `form_template_restore`,
`form_template_use_newsletter`, `form_template_look`, `form_template_preview_link`; `optin_way_save` takes the four fields of the form.
